//! M75 (DATA_MODEL.md 25): the schedules on this PC - the loop that asks what is due and the six steps, each done by
//! what the voice already does it with.

use super::*;
use crate::automations::clock::{self, Act, Clockwork, Doing, Hands};
use crate::automations::{session, words, Automation, Catalog, Draft, Step, Trigger as When, What};
use crate::calendar::PcZone;

/// The loop looks at least this often: a PC that slept or whose clock was changed is noticed within it.
const LOOK: u64 = 30;
/// How long the forecast is waited for before it is said.
const FORECAST: Duration = Duration::from_secs(5);
/// How long "say" waits for a voice request that is going on.
const QUIET: Duration = Duration::from_secs(60);

fn unix_now() -> i64 {
    (crate::auth::now_ms() / 1000) as i64
}

/// Without a schedule that can fire the loop sleeps until the file changes: an idle PC pays nothing.
pub(super) fn start(inner: &Arc<Inner>) {
    let store = inner.agent.automations().clone();
    let weak = Arc::downgrade(inner);
    let mut changed = store.subscribe();
    inner.handle.spawn(async move {
        let mut work = Clockwork::default();
        loop {
            let items = store.items();
            if !work.is_waiting() && !items.iter().any(|i| i.live().is_some()) {
                if changed.changed().await.is_err() {
                    break;
                }
                continue;
            }
            let Some(inner) = weak.upgrade() else { break };
            let now = unix_now();
            let due = clock::time_due(&items, &PcZone, now);
            for act in work.tick(&store, &PcZone, now, session::locked(), due) {
                inner.schedule_act(act);
            }
            drop(inner);
            let next = items
                .iter()
                .filter_map(|item| match item.live()?.0 {
                    When::Time { at, days } => clock::next_moment(&at, &days, &PcZone, now),
                    _ => None,
                })
                .min()
                .map_or(LOOK, |at| (at - now).clamp(1, LOOK as i64) as u64);
            let wait = if work.is_waiting() { next.min(5) } else { next };
            tokio::select! {
                () = tokio::time::sleep(Duration::from_secs(wait)) => {}
                seen = changed.changed() => if seen.is_err() { break },
            }
        }
    });
}

struct PcHands(Weak<Inner>);

impl Hands for PcHands {
    fn step<'a>(&'a self, step: &'a Step, trigger: &'a When) -> Doing<'a> {
        Box::pin(async move {
            let inner = self.0.upgrade().ok_or("Aisana is closing")?;
            inner.schedule_step(step, trigger).await
        })
    }
}

impl Inner {
    fn schedule_notify(&self, title: String, body: Option<String>) {
        self.agent.push_notification(crate::proto::NotifyReq { title, body, level: Some(crate::model::NotifLevel::Info), source: Some("schedule".into()) });
    }

    fn schedule_word(&self, key: &str, args: &[(&str, &str)]) -> String {
        words::say(self.language(), key, args).unwrap_or_default()
    }

    /// How a schedule is called in a notice: its name, else what starts it.
    fn schedule_name(&self, item: &Automation) -> String {
        if !item.name.is_empty() {
            return item.name.clone();
        }
        match item.parsed().map(|p| p.0) {
            Some(When::Time { at, .. }) => at,
            Some(When::Audio { device_name, .. }) => device_name,
            _ => item.id.clone(),
        }
    }

    fn schedule_act(self: &Arc<Self>, act: Act) {
        match act {
            Act::Run(item) => {
                let (store, hands) = (self.agent.automations().clone(), PcHands(Arc::downgrade(self)));
                self.handle.spawn(async move { clock::run_steps(&store, &item, &hands).await });
            }
            Act::Missed { item, at } => {
                let what = self.schedule_name(&item);
                self.schedule_notify(self.schedule_word("sched.notify_missed", &[("what", &what)]), None);
                // A reminder is shown however late it is, with the time it was for.
                let time = clock::clock_of(&PcZone, at)[11..].to_string();
                for step in item.parsed().map(|p| p.1).unwrap_or_default() {
                    if let Step::Remind { text } = step {
                        let body = self.schedule_word("sched.notify_was_due", &[("text", &text), ("time", &time)]);
                        self.remind_plate(&body);
                        self.schedule_notify(self.schedule_word("sched.notify_reminder", &[]), Some(body));
                    }
                }
            }
            // The locked screen shows that there is one, not what it says.
            Act::Bare { .. } => self.schedule_notify(self.schedule_word("sched.notify_reminder", &[]), None),
        }
    }

    async fn schedule_step(self: &Arc<Self>, step: &Step, trigger: &When) -> Result<(), String> {
        fn blocking<T: Send + 'static>(f: impl FnOnce() -> Result<T, String> + Send + 'static) -> impl std::future::Future<Output = Result<T, String>> {
            async move { tokio::task::spawn_blocking(f).await.map_err(|e| format!("The action did not finish: {e}"))? }
        }
        let agent = self.agent.clone();
        match step {
            Step::OpenApp { app } => {
                let mut apps: Vec<(String, String)> = self.installed.lock().unwrap().iter().map(|a| (a.name.clone(), a.voice_target().to_string())).collect();
                let app = app.clone();
                blocking(move || {
                    // Right after the start the list of programs is not read yet.
                    if apps.is_empty() {
                        apps = crate::installed::list_installed_apps().iter().map(|a| (a.name.clone(), a.voice_target().to_string())).collect();
                    }
                    let blocked = agent.clone();
                    let open = opener(apps, Some(agent.runner().clone()), move || blocked.assist_blocked_apps());
                    open(&app, &|| Ok(()))
                })
                .await
            }
            Step::Mode { mode_id } => {
                let (dir, name) = (agent.config_dir().to_path_buf(), mode_id.clone());
                let (mode, minutes) = blocking(move || {
                    let modes = super::super::modes::load(&dir);
                    let blocked = agent.assist_blocked_apps();
                    let chosen = super::super::modes::find(&modes, &name).ok_or("No such mode")?;
                    if chosen.apps.iter().any(|a| crate::installed::forbidden(&a.exe, &blocked)) {
                        return Err(super::super::screentask::PROTECTED_PROGRAM.to_string());
                    }
                    let minutes = super::super::modes::focus_of(&modes, &name);
                    super::super::modes::run(&dir, &name).map(|_| (name, minutes))
                })
                .await?;
                tracing::info!("automations: work mode started ({} letters)", mode.chars().count());
                if let Some(minutes) = minutes {
                    start_focus(&self.handle, &self.agent, &self.focus_timer, self.language(), minutes);
                }
                Ok(())
            }
            Step::MusicPlay => {
                let wanted = match trigger {
                    When::Audio { device_id, .. } => Some(device_id.clone()),
                    _ => None,
                };
                let outcome = blocking(move || {
                    // The music must not start from the speakers: only into the output that was plugged in.
                    if wanted.is_some_and(|id| crate::audio::default_output_id() != Some(id)) || crate::media_control::is_playing() {
                        return Ok(crate::media_control::SessionOutcome::Done);
                    }
                    Ok(crate::media_control::resume())
                })
                .await?;
                match outcome {
                    crate::media_control::SessionOutcome::Done => Ok(()),
                    crate::media_control::SessionOutcome::NoSession => {
                        let text = self.schedule_word("sched.notify_nothing_to_play", &[]);
                        self.plate(&text, false, 5);
                        Ok(())
                    }
                    _ => Err("The player did not start".into()),
                }
            }
            Step::Volume { level } => {
                let level = *level;
                blocking(move || crate::audio::set_volume(level)).await
            }
            Step::Say { what, text } => {
                let lang = self.language();
                let text = match what {
                    What::Text => text.clone().unwrap_or_default(),
                    What::Weather => {
                        let _ = tokio::time::timeout(FORECAST, agent.refresh_weather()).await;
                        let store = agent.store();
                        let sections = super::super::status::Sections { weather: store.get("weather"), sys: Value::Null, battery: Value::Null, media: Value::Null, ai: Value::Null, focus: Value::Null, reminder: None };
                        let answer = super::super::status::answer_for(super::super::status::Topic::Weather, &sections, lang, &crate::assistant::Local::now());
                        let args: Vec<(&str, &str)> = answer.args.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
                        words::say(lang, answer.key, &args).unwrap_or(answer.text)
                    }
                    What::Brief => day_brief(&agent, self.service.supervisor(), lang).await?,
                };
                self.schedule_say(text, lang).await;
                Ok(())
            }
            Step::Remind { text } => {
                self.remind_plate(text);
                self.schedule_notify(self.schedule_word("sched.notify_reminder", &[]), Some(text.clone()));
                Ok(())
            }
        }
    }

    /// Shows the words on the island and reads them aloud; a request the person is in the middle of goes first.
    async fn schedule_say(self: &Arc<Self>, text: String, lang: &'static str) {
        let began = Instant::now();
        while is_active(&self.driver().state().phase) && began.elapsed() < QUIET {
            tokio::time::sleep(Duration::from_millis(500)).await;
        }
        self.plate(&text, false, 10);
        if lang == "kk" && self.piper.voice_for("kk").is_none() && super::super::speak::voices_of("kk") == 0 {
            return super::super::startsound::play_done();
        }
        let (inner, style) = (self.clone(), self.service.speech_style());
        let _ = tokio::task::spawn_blocking(move || {
            inner.ducker.hold(super::super::duck::Who::Speech, inner.agent.voice_duck_enabled());
            if let Err(e) = super::super::speak::answer(&text, lang, style) {
                tracing::warn!("automations: speaking: {e}");
            }
            inner.ducker.hold(super::super::duck::Who::Speech, false);
        })
        .await;
    }
}

/// What a step may name on this PC: the installed programs that may be opened and the work modes without protected ones.
pub(super) struct PcCatalog {
    pub(super) apps: Vec<(String, String)>,
    pub(super) modes: Vec<super::super::modes::Mode>,
    pub(super) blocked: Vec<String>,
}

impl PcCatalog {
    /// The same admission as `opener`: the real exe is known and not one of "Do not touch".
    fn may_open(&self, program: &str) -> bool {
        crate::installed::exe_of(program).is_some_and(|exe| super::super::screentask::blocked(&exe, "", &self.blocked).is_none()) && !crate::installed::forbidden(program, &self.blocked)
    }

    fn may_run(&self, mode: &super::super::modes::Mode) -> bool {
        !mode.apps.iter().any(|a| crate::installed::forbidden(&a.exe, &self.blocked))
    }
}

impl Catalog for PcCatalog {
    fn app(&self, name: &str) -> Result<(), String> {
        let (_, program) = self.apps.iter().find(|a| a.0 == name).ok_or("That program is not installed")?;
        self.may_open(program).then_some(()).ok_or_else(|| super::super::screentask::PROTECTED_PROGRAM.to_string())
    }

    fn mode(&self, name: &str) -> Result<(), String> {
        let mode = self.modes.iter().find(|m| m.name == name).ok_or("No such mode")?;
        self.may_run(mode).then_some(()).ok_or_else(|| super::super::screentask::PROTECTED_PROGRAM.to_string())
    }
}

impl Inner {
    /// Reads the list of programs when the start has not yet (blocking).
    pub(super) fn schedule_catalog(&self) -> PcCatalog {
        let mut apps: Vec<(String, String)> = self.installed.lock().unwrap().iter().map(|a| (a.name.clone(), a.voice_target().to_string())).collect();
        if apps.is_empty() {
            apps = crate::installed::list_installed_apps().iter().map(|a| (a.name.clone(), a.voice_target().to_string())).collect();
        }
        PcCatalog { apps, modes: super::super::modes::load(self.agent.config_dir()), blocked: self.agent.assist_blocked_apps() }
    }

    /// Keeps a schedule of the window or of the voice, with the checks of this PC (blocking).
    pub(super) fn schedule_keep(&self, draft: &Draft) -> Result<Value, String> {
        self.agent.automations().upsert(draft, &self.schedule_catalog(), unix_now(), &crate::assistant::Local::now().iso())
    }
}

impl Host {
    /// What the window offers in the lists of a schedule (blocking).
    pub fn automation_options(&self) -> Value {
        let catalog = self.inner.schedule_catalog();
        let mut apps: Vec<&String> = catalog.apps.iter().filter(|a| catalog.may_open(&a.1)).map(|a| &a.0).collect();
        apps.sort_by_key(|n| n.to_lowercase());
        apps.dedup();
        let choice = |name: &str| json!({ "id": name, "name": name });
        json!({
            "apps": apps.iter().map(|n| choice(n)).collect::<Vec<_>>(),
            "modes": catalog.modes.iter().filter(|m| catalog.may_run(m)).map(|m| choice(&m.name)).collect::<Vec<_>>(),
            "audio": crate::audio::outputs(),
            "calendar": self.inner.agent.config().calendar.is_some(),
        })
    }

    pub fn automation_upsert(&self, draft: &Draft) -> Result<Value, String> {
        self.inner.schedule_keep(draft)
    }

    /// "Check now" of the window: the steps of one schedule at once; the schedule with its result comes back.
    pub async fn automation_run_now(&self, id: &str) -> Result<Value, String> {
        let store = self.inner.agent.automations().clone();
        let clock = crate::assistant::Local::now().iso();
        let item = store.claim_manual(id, &clock)?;
        clock::run_steps(&store, &item, &PcHands(Arc::downgrade(&self.inner))).await;
        store.view(id).ok_or_else(|| "There is no such schedule".to_string())
    }
}
