/**
 * T75.7: the button of each card that waits for a "yes". The window shows the label of this key; the PC takes that word
 * and its forms (`voice.word.<key>` of the dictionaries) for a spoken "yes". `agent/core/build.rs` reads the lines of
 * this table, so keep one card per line.
 */
export const CONFIRM_ACTIONS = {
  "voice.confirm.chat_send": "talk.btn_send",
  "voice.confirm.chat_send_unread": "talk.btn_send",
  "voice.confirm.screen_enter": "talk.btn_send",
  "voice.confirm.screen_enter_form": "island.act_press",
  "voice.confirm.screen_press": "island.act_press",
  "voice.confirm.screen_type": "island.act_type",
  "voice.confirm.screen_open": "common.open",
  "voice.confirm.screen_run": "island.act_run",
  "voice.confirm.agent_screen": "perm.allow",
  "voice.confirm.agent_question": "talk.answer_send",
  "voice.confirm.shutdown": "island.act_shutdown",
  "voice.confirm.shutdown_in": "island.act_shutdown",
  "voice.confirm.restart": "island.act_restart",
  "voice.confirm.sign_out": "island.act_sign_out",
  "voice.confirm.empty_bin": "island.act_empty",
  "voice.confirm.list_delete": "common.delete",
  "voice.confirm.close_force": "common.close",
  "voice.confirm.close_heavy": "common.close",
  "voice.confirm.close_window": "common.close",
  "voice.confirm.lock": "island.act_lock",
  "voice.confirm.sleep": "island.act_sleep",
  "voice.confirm.screen_pack": "island.act_download",
  "voice.confirm.screen_on": "island.act_enable",
  "voice.confirm.ask_web": "island.act_search",
  "voice.confirm.add_button": "island.act_add",
  "voice.confirm.save_button": "island.act_add",
  "voice.confirm.run": "island.act_exec",
  "voice.confirm.forget": "island.act_forget",
  "voice.confirm.ha": "island.act_toggle",
  "voice.confirm.guess": "talk.btn_confirm_action",
  "voice.confirm.schedule": "sched.talk_turn_on",
} as const;

/** The button of a card that is not in the table. */
export const DEFAULT_CONFIRM_ACTION = "talk.btn_confirm_action";

/** The action of the card `key`. */
export function confirmAction(key: string | undefined) {
  return key && Object.prototype.hasOwnProperty.call(CONFIRM_ACTIONS, key) ? CONFIRM_ACTIONS[key as keyof typeof CONFIRM_ACTIONS] : DEFAULT_CONFIRM_ACTION;
}
