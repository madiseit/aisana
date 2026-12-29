//! M75 (DATA_MODEL.md 25): the schedules on this PC - the loop that asks what is due and the six steps, each done by
//! what the voice already does it with.

use std::collections::HashSet;

use super::*;
use crate::automations::clock::{self, Act, Clockwork, Doing, Due, Hands};
use crate::automations::outputs::{self, Plugs, Watch};
use crate::automations::{meetings, phrase, session, words, Automation, Catalog, Draft, Step, Trigger as When, What};
use crate::calendar::PcZone;

/// The loop looks at least this often: a PC that slept or whose clock was changed is noticed within it.
const LOOK: u64 = 30;
/// How long the forecast is waited for before it is said.
const FORECAST: Duration = Duration::from_secs(5);
/// How long "say" waits for a voice request that is going on.
const QUIET: Duration = Duration::from_secs(60);
/// T76.5: how long the list of audio outputs is waited for, and when it is asked for again after no answer.
const OUTPUTS_WAIT: Duration = Duration::from_secs(2);
const OUTPUTS_AGAIN: Duration = Duration::from_secs(5);

fn unix_now() -> i64 {
    (crate::auth::now_ms() / 1000) as i64
}

/// Without a schedule that can fire the loop sleeps until the file changes: an idle PC pays nothing, and Windows is asked
/// about the headphones only while a schedule waits for them.
pub(super) fn start(inner: &Arc<Inner>) {
    let store = inner.agent.automations().clone();
    let weak = Arc::downgrade(inner);
    let mut changed = store.subscribe();
    inner.handle.spawn(async move {
        let mut work = Clockwork::default();
        let plugged = Arc::new(tokio::sync::Notify::new());
        let mut headphones: Option<(Watch, Heard)> = None;
        let mut reading = Reading::default();
        let mut look_again = false;
        loop {
            let items = store.items();
            let waits_for_audio = items.iter().any(|i| matches!(i.live(), Some((When::Audio { .. }, _))));
            if !waits_for_audio {
                headphones = None;
            } else if headphones.is_none() {
                headphones = Some((Watch::start(plugged.clone()), Heard::default()));
                look_again = true;
            }
            if !work.is_waiting() && !items.iter().any(|i| i.live().is_some()) {
                // A file another program held at the start is tried again; there is nothing to wake for it.
                if store.unread() {
                    tokio::time::sleep(Duration::from_secs(LOOK)).await;
                } else if changed.changed().await.is_err() {
                    break;
                }
                continue;
            }
            if let Some((_, heard)) = headphones.as_mut().filter(|_| look_again) {
                // Asked again soon when Windows did not say.
                look_again = !heard.take(reading.get(crate::audio::outputs, OUTPUTS_WAIT).await);
            }
            let Some(inner) = weak.upgrade() else { break };
            let (now_ms, now) = (crate::auth::now_ms() as i64, unix_now());
            let calendar = inner.agent.calendar_data();
            let mut due = clock::time_due(&items, &PcZone, now);
            if let Some((calendar, read_ms)) = &calendar {
                due.extend(meetings::due(&items, calendar, &PcZone, now, read_ms / 1000));
            }
            let mut settling = None;
            if let Some((_, Heard(Some((plugs, connected))))) = headphones.as_mut() {
                plugs.seen(connected, now_ms);
                for (device, since) in plugs.due(now_ms) {
                    for item in &items {
                        let waits = matches!(item.live(), Some((When::Audio { device_id, .. }, _)) if device_id == device);
                        if waits && since / 1000 >= item.armed {
                            due.push(Due { id: item.id.clone(), key: format!("audio-{since}"), at: now, as_of: None });
                        }
                    }
                }
                settling = plugs.settles_in(now_ms);
            }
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
                .chain(calendar.as_ref().and_then(|(calendar, _)| meetings::next(&items, calendar, &PcZone, now)))
                .min()
                .map_or(LOOK, |at| (at - now).clamp(1, LOOK as i64) as u64);
            let mut wait = Duration::from_secs(if work.is_waiting() { next.min(5) } else { next });
            if let Some(ms) = settling {
                wait = wait.min(Duration::from_millis(ms.max(100) as u64));
            }
            if look_again && headphones.is_some() {
                wait = wait.min(OUTPUTS_AGAIN);
            }
            tokio::select! {
                () = tokio::time::sleep(wait) => {}
                () = plugged.notified() => look_again = true,
                seen = changed.changed() => if seen.is_err() { break },
            }
        }
    });
}

/// T76.5: the list of outputs as it was asked for. One question at a time, waited for no longer than `wait`: a driver
/// that hangs holds neither the loop (the schedules of a time and of a meeting go on) nor more than one thread.
#[derive(Default)]
struct Reading(Option<tokio::task::JoinHandle<Option<HashSet<String>>>>);

impl Reading {
    /// The connected outputs; `None`: Windows did not say. A failed read is an empty list, so that is no answer too:
    /// it does not say that everything was pulled out.
    async fn get(&mut self, read: impl FnOnce() -> Vec<crate::audio::Output> + Send + 'static, wait: Duration) -> Option<HashSet<String>> {
        let asked = self.0.get_or_insert_with(|| {
            tokio::task::spawn_blocking(move || {
                let list = read();
                (!list.is_empty()).then(|| list.into_iter().filter(|o| o.connected).map(|o| o.id).collect())
            })
        });
        let answer = tokio::time::timeout(wait, asked).await.ok()?;
        self.0 = None;
        answer.ok().flatten()
    }
}

/// T76.5: what is known of the outputs: nothing until Windows has once said, and no answer changes nothing.
#[derive(Default)]
struct Heard(Option<(Plugs, HashSet<String>)>);

impl Heard {
    /// Whether there was an answer to take.
    fn take(&mut self, answer: Option<HashSet<String>>) -> bool {
        let Some(connected) = answer else { return false };
        match &mut self.0 {
            // What is connected when it is first said is no event.
            None => self.0 = Some((Plugs::start(&connected), connected)),
            Some((_, kept)) => *kept = connected,
        }
        true
    }
}

struct PcHands {
    inner: Weak<Inner>,
    as_of: Option<i64>,
}

impl Hands for PcHands {
    fn locked(&self) -> bool {
        session::locked()
    }

    fn held(&self) {
        if let Some(inner) = self.inner.upgrade() {
            inner.schedule_notify(inner.schedule_word("sched.notify_reminder", &[]), None);
        }
    }

    fn step<'a>(&'a self, step: &'a Step, trigger: &'a When) -> Doing<'a> {
        Box::pin(async move {
            let inner = self.inner.upgrade().ok_or("Aisana is closing")?;
            // Words from an old calendar say what time it is of.
            let marked = match step {
                Step::Remind { text } => Step::Remind { text: inner.schedule_as_of(text, self.as_of) },
                Step::Say { what: What::Text, text } => Step::Say { what: What::Text, text: text.as_deref().map(|t| inner.schedule_as_of(t, self.as_of)) },
                other => other.clone(),
            };
            inner.schedule_step(&marked, trigger).await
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

    fn schedule_as_of(&self, text: &str, as_of: Option<i64>) -> String {
        match as_of {
            Some(read) => self.schedule_word("sched.notify_as_of", &[("text", text), ("time", &clock::clock_of(&PcZone, read)[11..])]),
            None => text.to_string(),
        }
    }

    /// How a schedule is called in a notice: its name, else its phrase.
    fn schedule_name(&self, item: &Automation) -> String {
        if !item.name.is_empty() {
            return item.name.clone();
        }
        item.parsed().map_or_else(|| item.id.clone(), |(trigger, steps)| phrase::full(self.language(), &trigger, &steps))
    }

    fn schedule_act(self: &Arc<Self>, act: Act) {
        match act {
            Act::Run { item, as_of } => {
                let (store, hands) = (self.agent.automations().clone(), PcHands { inner: Arc::downgrade(self), as_of });
                self.handle.spawn(async move { clock::run_steps(&store, &item, &hands).await });
            }
            Act::Missed { item, at, as_of } => {
                let what = self.schedule_name(&item);
                self.schedule_notify(self.schedule_word("sched.notify_missed", &[("what", &what)]), None);
                // A reminder is shown however late it is, with the time it was for.
                let time = clock::clock_of(&PcZone, at)[11..].to_string();
                for step in item.parsed().map(|p| p.1).unwrap_or_default() {
                    if let Step::Remind { text } = step {
                        let body = self.schedule_as_of(&self.schedule_word("sched.notify_was_due", &[("text", &text), ("time", &time)]), as_of);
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
                let started = blocking(move || {
                    let modes = super::super::modes::load(&dir);
                    let blocked = agent.assist_blocked_apps();
                    let Some(chosen) = scheduled_mode(&modes, &name) else { return Ok(None) };
                    if chosen.apps.iter().any(|a| crate::installed::forbidden(&a.exe, &blocked)) {
                        return Err(super::super::screentask::PROTECTED_PROGRAM.to_string());
                    }
                    let minutes = super::super::modes::focus_of(&modes, &name);
                    super::super::modes::run(&dir, &name).map(|_| Some((name, minutes)))
                })
                .await?;
                let Some((mode, minutes)) = started else {
                    tracing::info!("automations: the work mode of a step was deleted, the step is skipped");
                    return Ok(());
                };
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
                    let default = wanted.as_ref().and_then(|_| crate::audio::default_output_id());
                    if !outputs::may_resume(wanted.as_deref(), default.as_deref(), crate::media_control::is_playing()) {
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
        let text = aloud(&text, lang);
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

/// T75.9: the words of a step as they are read aloud. A keyed answer ("nothing to report") is its phrase, not its code;
/// the plate translates the key by itself.
fn aloud(text: &str, lang: &str) -> String {
    let Some((key, args, english)) = super::super::status::decode(text) else { return text.to_string() };
    let args: Vec<(&str, &str)> = args.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
    words::say(lang, key, &args).unwrap_or(english)
}

/// T76.5: the mode of a step, by its whole name only: one that was deleted is not replaced by one that is called alike.
fn scheduled_mode<'a>(modes: &'a [super::super::modes::Mode], name: &str) -> Option<&'a super::super::modes::Mode> {
    modes.iter().find(|m| m.name == name)
}

/// What a step may name on this PC: the installed programs that may be opened and the work modes without protected ones.
pub(super) struct PcCatalog {
    pub(super) apps: Vec<(String, String)>,
    pub(super) modes: Vec<super::super::modes::Mode>,
    pub(super) blocked: Vec<String>,
}

impl PcCatalog {
    /// The same admission as `opener`: the real exe is known and not one of "Do not touch".
    pub(super) fn may_open(&self, program: &str) -> bool {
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
        // T76.5: a deleted mode stays in its schedule (the step is skipped), which can still be switched and changed.
        let Some(mode) = scheduled_mode(&self.modes, name) else { return Ok(()) };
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
            // T76.5: a mode that may not be run is not offered, and is not called deleted either.
            "modes": catalog.modes.iter().map(|m| json!({ "id": m.name, "name": m.name, "blocked": !catalog.may_run(m) })).collect::<Vec<_>>(),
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
        clock::run_steps(&store, &item, &PcHands { inner: Arc::downgrade(&self.inner), as_of: None }).await;
        store.view(id).ok_or_else(|| "There is no such schedule".to_string())
    }
}

#[cfg(test)]
mod output_tests {
    use super::*;
    use crate::audio::Output;
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn headset() -> Vec<Output> {
        vec![Output { id: "h".into(), name: "Headphones".into(), connected: true }]
    }

    /// T76.5: a read that failed or hangs is "not known", not "all pulled out".
    #[tokio::test]
    async fn t765_a_failed_read_of_the_outputs_does_not_make_the_headphones_new() {
        let mut reading = Reading::default();
        let mut heard = Heard::default();
        assert!(!heard.take(reading.get(Vec::new, OUTPUTS_WAIT).await), "nothing is known yet");
        assert!(heard.take(reading.get(headset, OUTPUTS_WAIT).await));
        assert!(!heard.take(reading.get(Vec::new, OUTPUTS_WAIT).await));
        assert!(!heard.take(reading.get(|| panic!("the driver"), OUTPUTS_WAIT).await));
        let (plugs, connected) = heard.0.as_mut().unwrap();
        plugs.seen(connected, 10_000);
        assert!(plugs.due(20_000).is_empty(), "they were there all along");
    }

    #[tokio::test]
    async fn t765_a_hung_read_is_waited_for_once_and_not_started_again() {
        static ASKED: AtomicUsize = AtomicUsize::new(0);
        let (release, hung) = std::sync::mpsc::channel::<()>();
        let mut reading = Reading::default();
        let short = Duration::from_millis(50);
        let first = reading.get(move || {
            ASKED.fetch_add(1, Ordering::SeqCst);
            let _ = hung.recv();
            headset()
        }, short);
        assert_eq!(first.await, None);
        let second = reading.get(|| {
            ASKED.fetch_add(1, Ordering::SeqCst);
            headset()
        }, short);
        assert_eq!(second.await, None);
        release.send(()).unwrap();
        assert_eq!(reading.get(Vec::new, OUTPUTS_WAIT).await, Some(HashSet::from(["h".to_string()])), "the answer that came late");
        assert_eq!(ASKED.load(Ordering::SeqCst), 1);
    }
}

#[cfg(test)]
mod mode_tests {
    use super::*;
    use crate::voice::modes::{find, Mode, ModeApp};

    /// T76.5: "Работа" was deleted and "Работа 2" is like it: the schedule starts nothing instead.
    #[test]
    fn t765_a_deleted_mode_is_not_replaced_by_one_called_alike() {
        let modes = [Mode { name: "Работа 2".into(), apps: vec![ModeApp { exe: "C:/a.exe".into(), monitor: None, rect: None }], focus_minutes: None }];
        assert!(find(&modes, "Работа").is_some(), "the search by likeness would take it");
        assert!(scheduled_mode(&modes, "Работа").is_none());
        assert_eq!(scheduled_mode(&modes, "Работа 2").map(|m| m.name.as_str()), Some("Работа 2"));
        // The schedule that names the deleted one is still kept, switched and changed.
        let catalog = PcCatalog { apps: Vec::new(), modes: modes.to_vec(), blocked: Vec::new() };
        assert_eq!(catalog.mode("Работа"), Ok(()));
    }
}

#[cfg(test)]
mod aloud_tests {
    use super::aloud;

    #[test]
    fn t759_an_empty_summary_is_read_as_a_phrase() {
        let empty = crate::voice::worded::brief_none();
        assert_eq!(aloud(&empty, "ru"), "Рассказывать нечего");
        for lang in ["en", "zh", "hi", "es", "ar", "fr", "pt", "ru", "de", "ja", "kk"] {
            let said = aloud(&empty, lang);
            assert!(!said.is_empty() && !said.contains("voice.") && !said.contains(['{', '\u{1}']), "{lang}: {said:?}");
            assert!(lang == "en" || said != crate::voice::brief::NOTHING, "{lang}: the phrase of the language");
        }
        assert_eq!(aloud("Алматы: ясно, 5°C.", "ru"), "Алматы: ясно, 5°C.");
    }
}
