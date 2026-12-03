// Fluent UI System Icons in place of the Mac's SF Symbols, one name per use (see section 25 of
// docs/windows-parity.md). Only the icons imported here end up in the app.
import home from "@fluentui/svg-icons/icons/home_20_regular.svg?raw";
import globe from "@fluentui/svg-icons/icons/globe_20_regular.svg?raw";
import chat from "@fluentui/svg-icons/icons/chat_multiple_20_regular.svg?raw";
import review from "@fluentui/svg-icons/icons/mail_inbox_all_20_regular.svg?raw";
import conflicts from "@fluentui/svg-icons/icons/branch_20_regular.svg?raw";
import profile from "@fluentui/svg-icons/icons/person_20_regular.svg?raw";
import projects from "@fluentui/svg-icons/icons/folder_20_regular.svg?raw";
import knowledge from "@fluentui/svg-icons/icons/library_20_regular.svg?raw";
import journal from "@fluentui/svg-icons/icons/book_20_regular.svg?raw";
import timeline from "@fluentui/svg-icons/icons/history_20_regular.svg?raw";
import compose from "@fluentui/svg-icons/icons/compose_20_regular.svg?raw";
import search from "@fluentui/svg-icons/icons/search_20_regular.svg?raw";
import share from "@fluentui/svg-icons/icons/arrow_swap_20_regular.svg?raw";
import panel from "@fluentui/svg-icons/icons/panel_right_20_regular.svg?raw";
import panelLeft from "@fluentui/svg-icons/icons/panel_left_20_regular.svg?raw";
import settings from "@fluentui/svg-icons/icons/settings_20_regular.svg?raw";
import back from "@fluentui/svg-icons/icons/chevron_left_20_regular.svg?raw";
import chevronDown from "@fluentui/svg-icons/icons/chevron_down_20_regular.svg?raw";
import approve from "@fluentui/svg-icons/icons/checkmark_circle_20_regular.svg?raw";
import check from "@fluentui/svg-icons/icons/checkmark_20_regular.svg?raw";
import bolt from "@fluentui/svg-icons/icons/flash_20_regular.svg?raw";
import shield from "@fluentui/svg-icons/icons/shield_checkmark_20_regular.svg?raw";
import drive from "@fluentui/svg-icons/icons/hard_drive_20_regular.svg?raw";
import folderAdd from "@fluentui/svg-icons/icons/folder_add_20_regular.svg?raw";
import folderOpen from "@fluentui/svg-icons/icons/folder_open_20_regular.svg?raw";
import cloud from "@fluentui/svg-icons/icons/cloud_20_regular.svg?raw";
import copy from "@fluentui/svg-icons/icons/copy_20_regular.svg?raw";
import checklist from "@fluentui/svg-icons/icons/task_list_ltr_20_regular.svg?raw";
import wand from "@fluentui/svg-icons/icons/wand_20_regular.svg?raw";
import sparkle from "@fluentui/svg-icons/icons/sparkle_20_regular.svg?raw";
import brain from "@fluentui/svg-icons/icons/brain_circuit_20_regular.svg?raw";
import trash from "@fluentui/svg-icons/icons/delete_20_regular.svg?raw";
import rename from "@fluentui/svg-icons/icons/rename_20_regular.svg?raw";
import more from "@fluentui/svg-icons/icons/more_horizontal_20_regular.svg?raw";
import info from "@fluentui/svg-icons/icons/info_20_regular.svg?raw";
import warning from "@fluentui/svg-icons/icons/warning_20_regular.svg?raw";
import moon from "@fluentui/svg-icons/icons/weather_moon_20_regular.svg?raw";
import inbox from "@fluentui/svg-icons/icons/tray_item_add_20_regular.svg?raw";
import download from "@fluentui/svg-icons/icons/arrow_download_20_regular.svg?raw";
import dismiss from "@fluentui/svg-icons/icons/dismiss_20_regular.svg?raw";
import dismissCircle from "@fluentui/svg-icons/icons/dismiss_circle_20_regular.svg?raw";
import minimize from "@fluentui/svg-icons/icons/subtract_20_regular.svg?raw";
import maximize from "@fluentui/svg-icons/icons/maximize_20_regular.svg?raw";
import restore from "@fluentui/svg-icons/icons/square_multiple_20_regular.svg?raw";
import power from "@fluentui/svg-icons/icons/power_20_regular.svg?raw";
import window from "@fluentui/svg-icons/icons/window_20_regular.svg?raw";
import edit from "@fluentui/svg-icons/icons/edit_20_regular.svg?raw";
import save from "@fluentui/svg-icons/icons/save_20_regular.svg?raw";
import paste from "@fluentui/svg-icons/icons/clipboard_paste_20_regular.svg?raw";
import pen from "@fluentui/svg-icons/icons/pen_20_regular.svg?raw";
import devices from "@fluentui/svg-icons/icons/phone_laptop_20_regular.svg?raw";
import connected from "@fluentui/svg-icons/icons/plug_connected_20_regular.svg?raw";
import arrowDownCircle from "@fluentui/svg-icons/icons/arrow_circle_down_20_regular.svg?raw";

export const icons = {
  home,
  globe,
  chat,
  review,
  conflicts,
  profile,
  projects,
  knowledge,
  journal,
  timeline,
  compose,
  search,
  share,
  panel,
  panelLeft,
  settings,
  back,
  chevronDown,
  approve,
  check,
  bolt,
  shield,
  drive,
  folderAdd,
  folderOpen,
  cloud,
  copy,
  checklist,
  wand,
  sparkle,
  brain,
  trash,
  rename,
  more,
  info,
  warning,
  moon,
  inbox,
  download,
  dismiss,
  dismissCircle,
  minimize,
  maximize,
  restore,
  power,
  window,
  edit,
  save,
  paste,
  pen,
  devices,
  connected,
  arrowDownCircle,
};
export type IconName = keyof typeof icons;
