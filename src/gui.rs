use crate::api::{self, AudioGetResponse, Track, DEFAULT_ANDROID_UA};
use crate::covers;
use crate::player::{PlayerCmd, PlayerEvent};
use crate::storage;
use crate::theme;
use crate::updater;
use eframe::egui;
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState, hotkey::{Code, HotKey}};
use tray_icon::{Icon as TrayIconImage, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent, menu::{Menu, MenuEvent, MenuItem}};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, TryRecvError};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const FILTER_AUTOLOAD_ERROR_TEXT: &str = "\u{0410}\u{0432}\u{0442}\u{043E}\u{0437}\u{0430}\u{0433}\u{0440}\u{0443}\u{0437}\u{043A}\u{0430}: \u{043E}\u{0448}\u{0438}\u{0431}\u{043A}\u{0430}";
const SIMILAR_TRACKS_MENU: &str = "\u{041f}\u{043e}\u{0445}\u{043e}\u{0436}\u{0438}\u{0435} \u{0442}\u{0440}\u{0435}\u{043a}\u{0438}";
const SAVE_MP3_MENU: &str = "\u{0421}\u{043e}\u{0445}\u{0440}\u{0430}\u{043d}\u{0438}\u{0442}\u{044c} MP3";
const SAVE_NO_TRACK_TEXT: &str = "\u{041d}\u{0435}\u{0442} \u{0430}\u{043a}\u{0442}\u{0438}\u{0432}\u{043d}\u{043e}\u{0433}\u{043e} \u{0442}\u{0440}\u{0435}\u{043a}\u{0430}";
const SAVE_NO_DIR_TEXT: &str = "\u{041d}\u{0435} \u{043d}\u{0430}\u{0439}\u{0434}\u{0435}\u{043d}\u{0430} \u{043f}\u{0430}\u{043f}\u{043a}\u{0430} \u{041c}\u{0443}\u{0437}\u{044b}\u{043a}\u{0430} \u{0438}\u{043b}\u{0438} \u{0417}\u{0430}\u{0433}\u{0440}\u{0443}\u{0437}\u{043a}\u{0438}";
const SAVE_SAVING_PREFIX: &str = "\u{0421}\u{043e}\u{0445}\u{0440}\u{0430}\u{043d}\u{0435}\u{043d}\u{0438}\u{0435}: ";
const SAVE_DONE_PREFIX: &str = "\u{0421}\u{043e}\u{0445}\u{0440}\u{0430}\u{043d}\u{0435}\u{043d}\u{043e}: ";
const CREDENTIALS_SAVE_ERROR_TEXT: &str = "\u{041D}\u{0435} \u{0443}\u{0434}\u{0430}\u{043B}\u{043E}\u{0441}\u{044C} \u{0441}\u{043E}\u{0445}\u{0440}\u{0430}\u{043D}\u{0438}\u{0442}\u{044C} \u{043B}\u{043E}\u{0433}\u{0438}\u{043D}";
const PLAYER_CHANNEL_CLOSED_TEXT: &str = "\u{043F}\u{043B}\u{0435}\u{0435}\u{0440} \u{043D}\u{0435}\u{0434}\u{043E}\u{0441}\u{0442}\u{0443}\u{043F}\u{0435}\u{043D}";
const MEDIA_KEYS_UNAVAILABLE_PREFIX: &str = "\u{041c}\u{0435}\u{0434}\u{0438}\u{0430}-\u{043a}\u{043b}\u{0430}\u{0432}\u{0438}\u{0448}\u{0438} \u{043d}\u{0435}\u{0434}\u{043e}\u{0441}\u{0442}\u{0443}\u{043f}\u{043d}\u{044b}: ";
const MEDIA_KEYS_BUSY_PREFIX: &str = "\u{041c}\u{0435}\u{0434}\u{0438}\u{0430}-\u{043a}\u{043b}\u{0430}\u{0432}\u{0438}\u{0448}\u{0438} \u{0437}\u{0430}\u{043d}\u{044f}\u{0442}\u{044b}: ";
const TRAY_UNAVAILABLE_PREFIX: &str = "\u{0422}\u{0440}\u{0435}\u{0439} \u{043d}\u{0435}\u{0434}\u{043e}\u{0441}\u{0442}\u{0443}\u{043f}\u{0435}\u{043d}: ";
const SAVED_TRACK_UNAVAILABLE_TEXT: &str = "\u{0421}\u{043e}\u{0445}\u{0440}\u{0430}\u{043d}\u{0451}\u{043d}\u{043d}\u{044b}\u{0439} \u{0442}\u{0440}\u{0435}\u{043a} \u{043d}\u{0435}\u{0434}\u{043e}\u{0441}\u{0442}\u{0443}\u{043f}\u{0435}\u{043d}";
const TOKEN_EXPIRED_TEXT: &str = "\u{0422}\u{043e}\u{043a}\u{0435}\u{043d} \u{0438}\u{0441}\u{0442}\u{0451}\u{043a}, \u{0432}\u{043e}\u{0439}\u{0434}\u{0438}\u{0442}\u{0435} \u{0441}\u{043d}\u{043e}\u{0432}\u{0430}";
const DOWNLOADING_PREFIX: &str = "\u{0417}\u{0430}\u{0433}\u{0440}\u{0443}\u{0437}\u{043a}\u{0430}: ";
const TOKEN_NOT_FOUND_TEXT: &str = "\u{041e}\u{0448}\u{0438}\u{0431}\u{043a}\u{0430} VK API: \u{0442}\u{043e}\u{043a}\u{0435}\u{043d} \u{043d}\u{0435} \u{043d}\u{0430}\u{0439}\u{0434}\u{0435}\u{043d}";
const BROWSER_OPEN_ERROR_TEXT: &str = "\u{041d}\u{0435} \u{0443}\u{0434}\u{0430}\u{043b}\u{043e}\u{0441}\u{044c} \u{043e}\u{0442}\u{043a}\u{0440}\u{044b}\u{0442}\u{044c} \u{0431}\u{0440}\u{0430}\u{0443}\u{0437}\u{0435}\u{0440}";
const HOTKEY_NAME_PLAY_PAUSE: &str = "\u{041f}\u{0443}\u{0441}\u{043a}/\u{043f}\u{0430}\u{0443}\u{0437}\u{0430}";
const HOTKEY_NAME_STOP: &str = "\u{0421}\u{0442}\u{043e}\u{043f}";
const HOTKEY_NAME_NEXT: &str = "\u{0414}\u{0430}\u{043b}\u{0435}\u{0435}";
const HOTKEY_NAME_PREV: &str = "\u{041d}\u{0430}\u{0437}\u{0430}\u{0434}";
const REC_NO_SUITABLE_TRACKS_TEXT: &str = "\u{0411}\u{043E}\u{043B}\u{044C}\u{0448}\u{0435} \u{043D}\u{0435}\u{0442} \u{043F}\u{043E}\u{0434}\u{0445}\u{043E}\u{0434}\u{044F}\u{0449}\u{0438}\u{0445} \u{0442}\u{0440}\u{0435}\u{043A}\u{043E}\u{0432}";
const LOADING_MORE_TEXT: &str = "Загружаю ещё…";
const EMPTY_MY_MUSIC_MAIN: &str = "Здесь пока пусто";
const EMPTY_MY_MUSIC_SUB: &str = "Добавьте треки через поиск";
const EMPTY_FILTER_MAIN: &str = "Ничего не найдено";
const EMPTY_FILTER_SUB: &str = "Измените запрос или очистите фильтр";
const EMPTY_SEARCH_IDLE_MAIN: &str = "Поиск музыки";
const EMPTY_SEARCH_IDLE_SUB: &str = "Введите название трека или исполнителя";
const EMPTY_SEARCH_NONE_MAIN: &str = "Ничего не найдено";
const EMPTY_SEARCH_NONE_SUB: &str = "Попробуйте изменить запрос";
const EMPTY_PLAYLISTS_MAIN: &str = "Плейлистов пока нет";
const EMPTY_PLAYLISTS_SUB: &str = "Создайте плейлист во ВКонтакте";
const EMPTY_PLAYLIST_TRACKS_MAIN: &str = "В плейлисте пока пусто";
const EMPTY_PLAYLIST_TRACKS_SUB: &str = "Добавьте в него треки во ВКонтакте";
const EMPTY_REC_NO_MORE_MAIN: &str = "Рекомендаций больше нет";
const EMPTY_REC_NO_MORE_SUB: &str = "Нажмите «Обновить», чтобы получить новую подборку";
const EMPTY_RECENT_MAIN: &str = "Вы ещё ничего не слушали";
const CLEAR_TOOLTIP: &str = "Очистить";
const ADD_FAILED_TEXT: &str = "Не удалось добавить трек";
const DELETE_FAILED_TEXT: &str = "Не удалось удалить трек";
const COPY_TITLE_MENU: &str = "Копировать название";
const TITLE_COPIED_TEXT: &str = "Название скопировано";
const SIMILAR_TO_PREFIX: &str = "Похожие на: ";
const REC_RESET_LABEL: &str = "Сбросить";
const TRACK_ROW_HEIGHT: f32 = 48.0;
const LIST_ROW_GAP: f32 = 2.0;
const ROW_INDEX_W: f32 = 34.0;
const ROW_COVER_LEFT: f32 = 38.0;
const ICON_STROKE: f32 = 1.5;
const GRID_GAP: f32 = 12.0;
const GRID_MIN_CARD: f32 = 136.0;
// Keeps the visible cards well under the 90-texture LRU, otherwise covers would reload in a loop.
const GRID_MAX_COLUMNS: usize = 10;
const GRID_CARD_PAD: f32 = 6.0;
const GRID_TEXT_H: f32 = 58.0;
const LIST_SIDE_INSET: f32 = 8.0;
const ROW_SIDE_INSET: f32 = LIST_SIDE_INSET;
const ADD_TRACK_TOOLTIP: &str = "\u{0414}\u{043E}\u{0431}\u{0430}\u{0432}\u{0438}\u{0442}\u{044C} \u{0432} \u{043C}\u{043E}\u{044E} \u{043C}\u{0443}\u{0437}\u{044B}\u{043A}\u{0443}";
const REMOVE_TRACK_TOOLTIP: &str = "\u{0423}\u{0434}\u{0430}\u{043B}\u{0438}\u{0442}\u{044C}";
const NOTHING_PLAYING_TEXT: &str = "\u{041D}\u{0438}\u{0447}\u{0435}\u{0433}\u{043E} \u{043D}\u{0435} \u{0438}\u{0433}\u{0440}\u{0430}\u{0435}\u{0442}";
const PREV_TOOLTIP: &str = "\u{041F}\u{0440}\u{0435}\u{0434}\u{044B}\u{0434}\u{0443}\u{0449}\u{0438}\u{0439}";
const PLAY_TOOLTIP: &str = "\u{0418}\u{0433}\u{0440}\u{0430}\u{0442}\u{044C}  \u{00B7}  \u{041F}\u{0440}\u{043E}\u{0431}\u{0435}\u{043B}";
const PAUSE_TOOLTIP: &str = "\u{041F}\u{0430}\u{0443}\u{0437}\u{0430}  \u{00B7}  \u{041F}\u{0440}\u{043E}\u{0431}\u{0435}\u{043B}";
const NEXT_TOOLTIP: &str = "\u{0421}\u{043B}\u{0435}\u{0434}\u{0443}\u{044E}\u{0449}\u{0438}\u{0439}";
const SHUFFLE_ON_TOOLTIP: &str = "\u{041F}\u{0435}\u{0440}\u{0435}\u{043C}\u{0435}\u{0448}\u{0438}\u{0432}\u{0430}\u{043D}\u{0438}\u{0435} \u{0432}\u{043A}\u{043B}\u{044E}\u{0447}\u{0435}\u{043D}\u{043E}";
const SHUFFLE_OFF_TOOLTIP: &str = "\u{041F}\u{0435}\u{0440}\u{0435}\u{043C}\u{0435}\u{0448}\u{0438}\u{0432}\u{0430}\u{043D}\u{0438}\u{0435} \u{0432}\u{044B}\u{043A}\u{043B}\u{044E}\u{0447}\u{0435}\u{043D}\u{043E}";
const REPEAT_OFF_TOOLTIP: &str = "\u{041F}\u{043E}\u{0432}\u{0442}\u{043E}\u{0440} \u{0432}\u{044B}\u{043A}\u{043B}\u{044E}\u{0447}\u{0435}\u{043D}";
const REPEAT_ALL_TOOLTIP: &str = "\u{041F}\u{043E}\u{0432}\u{0442}\u{043E}\u{0440} \u{0432}\u{0441}\u{0435}\u{0445} \u{0442}\u{0440}\u{0435}\u{043A}\u{043E}\u{0432}";
const REPEAT_ONE_TOOLTIP: &str = "\u{041F}\u{043E}\u{0432}\u{0442}\u{043E}\u{0440} \u{043E}\u{0434}\u{043D}\u{043E}\u{0433}\u{043E} \u{0442}\u{0440}\u{0435}\u{043A}\u{0430}";
const MUTE_TOOLTIP: &str = "\u{0412}\u{044B}\u{043A}\u{043B}\u{044E}\u{0447}\u{0438}\u{0442}\u{044C} \u{0437}\u{0432}\u{0443}\u{043A}";
const UNMUTE_TOOLTIP: &str = "\u{0412}\u{043A}\u{043B}\u{044E}\u{0447}\u{0438}\u{0442}\u{044C} \u{0437}\u{0432}\u{0443}\u{043A}";
const MENU_TOOLTIP: &str = "\u{041C}\u{0435}\u{043D}\u{044E}";
const UPDATE_CHECK_LABEL: &str = "\u{041F}\u{0440}\u{043E}\u{0432}\u{0435}\u{0440}\u{0438}\u{0442}\u{044C} \u{043E}\u{0431}\u{043D}\u{043E}\u{0432}\u{043B}\u{0435}\u{043D}\u{0438}\u{044F}";
const UPDATE_CHECKING_TEXT: &str = "\u{041F}\u{0440}\u{043E}\u{0432}\u{0435}\u{0440}\u{043A}\u{0430} \u{043E}\u{0431}\u{043D}\u{043E}\u{0432}\u{043B}\u{0435}\u{043D}\u{0438}\u{0439}...";
const UPDATE_UP_TO_DATE_TEXT: &str = "\u{0423}\u{0441}\u{0442}\u{0430}\u{043D}\u{043E}\u{0432}\u{043B}\u{0435}\u{043D}\u{0430} \u{043F}\u{043E}\u{0441}\u{043B}\u{0435}\u{0434}\u{043D}\u{044F}\u{044F} \u{0432}\u{0435}\u{0440}\u{0441}\u{0438}\u{044F}";
const UPDATE_AVAILABLE_PREFIX: &str = "\u{0414}\u{043E}\u{0441}\u{0442}\u{0443}\u{043F}\u{043D}\u{043E} \u{043E}\u{0431}\u{043D}\u{043E}\u{0432}\u{043B}\u{0435}\u{043D}\u{0438}\u{0435} ";
const UPDATE_PILL_PREFIX: &str = "\u{041E}\u{0431}\u{043D}\u{043E}\u{0432}\u{0438}\u{0442}\u{044C} ";
const UPDATE_DOWNLOADING_TEXT: &str = "\u{0417}\u{0430}\u{0433}\u{0440}\u{0443}\u{0437}\u{043A}\u{0430}...";
const UPDATE_RELEASE_LABEL: &str = "\u{0421}\u{0442}\u{0440}\u{0430}\u{043D}\u{0438}\u{0446}\u{0430} \u{0440}\u{0435}\u{043B}\u{0438}\u{0437}\u{0430}";
const LOGOUT_LABEL: &str = "\u{0412}\u{044B}\u{0439}\u{0442}\u{0438}";
const FILTER_HINT: &str = "\u{041F}\u{043E}\u{0438}\u{0441}\u{043A} \u{043F}\u{043E} \u{043C}\u{043E}\u{0435}\u{0439} \u{043C}\u{0443}\u{0437}\u{044B}\u{043A}\u{0435}";
const SEARCH_HINT: &str = "\u{041F}\u{043E}\u{0438}\u{0441}\u{043A} \u{0442}\u{0440}\u{0435}\u{043A}\u{043E}\u{0432} \u{0432} VK";
const JUMP_TO_CURRENT_TOOLTIP: &str = "\u{041F}\u{0435}\u{0440}\u{0435}\u{0439}\u{0442}\u{0438} \u{043A} \u{0442}\u{0435}\u{043A}\u{0443}\u{0449}\u{0435}\u{043C}\u{0443} \u{0442}\u{0440}\u{0435}\u{043A}\u{0443}";
const TAB_MY_MUSIC_LABEL: &str = "\u{041C}\u{043E}\u{044F} \u{043C}\u{0443}\u{0437}\u{044B}\u{043A}\u{0430}";
const TAB_PLAYLISTS_LABEL: &str = "\u{041F}\u{043B}\u{0435}\u{0439}\u{043B}\u{0438}\u{0441}\u{0442}\u{044B}";
const TAB_SEARCH_LABEL: &str = "\u{041F}\u{043E}\u{0438}\u{0441}\u{043A}";
const TAB_RECOMMENDATIONS_LABEL: &str = "\u{0420}\u{0435}\u{043A}\u{043E}\u{043C}\u{0435}\u{043D}\u{0434}\u{0430}\u{0446}\u{0438}\u{0438}";
const TAB_RECENT_LABEL: &str = "\u{041D}\u{0435}\u{0434}\u{0430}\u{0432}\u{043D}\u{0438}\u{0435}";
const RECENT_RESOLVE_HALT_TEXT: &str = "\u{041E}\u{0431}\u{043D}\u{043E}\u{0432}\u{043B}\u{0435}\u{043D}\u{0438}\u{0435} \u{0441}\u{043F}\u{0438}\u{0441}\u{043A}\u{0430} \u{043F}\u{0440}\u{0438}\u{043E}\u{0441}\u{0442}\u{0430}\u{043D}\u{043E}\u{0432}\u{043B}\u{0435}\u{043D}\u{043E}";
const RECENT_LOADING_TEXT: &str = "\u{0417}\u{0430}\u{0433}\u{0440}\u{0443}\u{0436}\u{0430}\u{044E}\u{2026}";
const BACK_LABEL: &str = "\u{041D}\u{0430}\u{0437}\u{0430}\u{0434}";
const FIND_LABEL: &str = "\u{041D}\u{0430}\u{0439}\u{0442}\u{0438}";
const REFRESH_LABEL: &str = "\u{041E}\u{0431}\u{043D}\u{043E}\u{0432}\u{0438}\u{0442}\u{044C}";
const RETRY_LABEL: &str = "\u{041F}\u{043E}\u{0432}\u{0442}\u{043E}\u{0440}\u{0438}\u{0442}\u{044C}";
const SEARCH_FOUND_PREFIX: &str = "\u{041D}\u{0430}\u{0439}\u{0434}\u{0435}\u{043D}\u{043E}: ";
const UNAVAILABLE_TOOLTIP: &str = "\u{041D}\u{0435}\u{0434}\u{043E}\u{0441}\u{0442}\u{0443}\u{043F}\u{0435}\u{043D} \u{0432} VK";
const ERR_MY_MUSIC_SUB: &str = "\u{041F}\u{0440}\u{043E}\u{0432}\u{0435}\u{0440}\u{044C}\u{0442}\u{0435} \u{043F}\u{043E}\u{0434}\u{043A}\u{043B}\u{044E}\u{0447}\u{0435}\u{043D}\u{0438}\u{0435} \u{043A} \u{0438}\u{043D}\u{0442}\u{0435}\u{0440}\u{043D}\u{0435}\u{0442}\u{0443}";
const ERR_RETRY_SUB: &str = "\u{041F}\u{043E}\u{043F}\u{0440}\u{043E}\u{0431}\u{0443}\u{0439}\u{0442}\u{0435} \u{0435}\u{0449}\u{0451} \u{0440}\u{0430}\u{0437}";
const ERR_MY_MUSIC_MAIN: &str = "\u{041D}\u{0435} \u{0443}\u{0434}\u{0430}\u{043B}\u{043E}\u{0441}\u{044C} \u{0437}\u{0430}\u{0433}\u{0440}\u{0443}\u{0437}\u{0438}\u{0442}\u{044C} \u{043C}\u{0443}\u{0437}\u{044B}\u{043A}\u{0443}";
const ERR_PLAYLISTS_MAIN: &str = "\u{041D}\u{0435} \u{0443}\u{0434}\u{0430}\u{043B}\u{043E}\u{0441}\u{044C} \u{0437}\u{0430}\u{0433}\u{0440}\u{0443}\u{0437}\u{0438}\u{0442}\u{044C} \u{043F}\u{043B}\u{0435}\u{0439}\u{043B}\u{0438}\u{0441}\u{0442}\u{044B}";
const ERR_PLAYLIST_MAIN: &str = "\u{041D}\u{0435} \u{0443}\u{0434}\u{0430}\u{043B}\u{043E}\u{0441}\u{044C} \u{0437}\u{0430}\u{0433}\u{0440}\u{0443}\u{0437}\u{0438}\u{0442}\u{044C} \u{043F}\u{043B}\u{0435}\u{0439}\u{043B}\u{0438}\u{0441}\u{0442}";
const ERR_SEARCH_MAIN: &str = "\u{041F}\u{043E}\u{0438}\u{0441}\u{043A} \u{043D}\u{0435} \u{0443}\u{0434}\u{0430}\u{043B}\u{0441}\u{044F}";
const ERR_REC_MAIN: &str = "\u{0420}\u{0435}\u{043A}\u{043E}\u{043C}\u{0435}\u{043D}\u{0434}\u{0430}\u{0446}\u{0438}\u{0438} \u{043D}\u{0435} \u{0437}\u{0430}\u{0433}\u{0440}\u{0443}\u{0437}\u{0438}\u{043B}\u{0438}\u{0441}\u{044C}";
const NO_CONNECTION_TEXT: &str = "\u{041D}\u{0435}\u{0442} \u{043F}\u{043E}\u{0434}\u{043A}\u{043B}\u{044E}\u{0447}\u{0435}\u{043D}\u{0438}\u{044F} \u{043A} \u{0438}\u{043D}\u{0442}\u{0435}\u{0440}\u{043D}\u{0435}\u{0442}\u{0443}";
const VK_SLOW_TEXT: &str = "VK \u{043D}\u{0435} \u{043E}\u{0442}\u{0432}\u{0435}\u{0447}\u{0430}\u{0435}\u{0442}. \u{041F}\u{043E}\u{043F}\u{0440}\u{043E}\u{0431}\u{0443}\u{0439}\u{0442}\u{0435} \u{0435}\u{0449}\u{0451} \u{0440}\u{0430}\u{0437}";
const VK_CAPTCHA_TEXT: &str = "VK \u{043F}\u{0440}\u{043E}\u{0441}\u{0438}\u{0442} \u{043F}\u{043E}\u{0434}\u{0442}\u{0432}\u{0435}\u{0440}\u{0434}\u{0438}\u{0442}\u{044C}, \u{0447}\u{0442}\u{043E} \u{0432}\u{044B} \u{043D}\u{0435} \u{0440}\u{043E}\u{0431}\u{043E}\u{0442}";
const LOAD_FAILED_TEXT: &str = "\u{0421}\u{0435}\u{0440}\u{0432}\u{0438}\u{0441} VK \u{0432}\u{0440}\u{0435}\u{043C}\u{0435}\u{043D}\u{043D}\u{043E} \u{043D}\u{0435}\u{0434}\u{043E}\u{0441}\u{0442}\u{0443}\u{043F}\u{0435}\u{043D}";
const SESSION_EXPIRED_TEXT: &str = "\u{0421}\u{0435}\u{0441}\u{0441}\u{0438}\u{044F} \u{0438}\u{0441}\u{0442}\u{0435}\u{043A}\u{043B}\u{0430}. \u{0412}\u{043E}\u{0439}\u{0434}\u{0438}\u{0442}\u{0435} \u{0441}\u{043D}\u{043E}\u{0432}\u{0430}";
const SAVE_MP3_FAILED_TEXT: &str = "\u{041D}\u{0435} \u{0443}\u{0434}\u{0430}\u{043B}\u{043E}\u{0441}\u{044C} \u{0441}\u{043E}\u{0445}\u{0440}\u{0430}\u{043D}\u{0438}\u{0442}\u{044C} MP3";
const PLAYBACK_FAILED_TEXT: &str = "\u{041D}\u{0435} \u{0443}\u{0434}\u{0430}\u{043B}\u{043E}\u{0441}\u{044C} \u{0432}\u{043E}\u{0441}\u{043F}\u{0440}\u{043E}\u{0438}\u{0437}\u{0432}\u{0435}\u{0441}\u{0442}\u{0438} \u{0442}\u{0440}\u{0435}\u{043A}";
const LIST_LOAD_FAILED_TEXT: &str = "\u{041D}\u{0435} \u{0443}\u{0434}\u{0430}\u{043B}\u{043E}\u{0441}\u{044C} \u{0437}\u{0430}\u{0433}\u{0440}\u{0443}\u{0437}\u{0438}\u{0442}\u{044C} \u{0441}\u{043F}\u{0438}\u{0441}\u{043E}\u{043A}";
const UPDATE_FAILED_TEXT: &str = "\u{041D}\u{0435} \u{0443}\u{0434}\u{0430}\u{043B}\u{043E}\u{0441}\u{044C} \u{043E}\u{0431}\u{043D}\u{043E}\u{0432}\u{0438}\u{0442}\u{044C} \u{043F}\u{0440}\u{0438}\u{043B}\u{043E}\u{0436}\u{0435}\u{043D}\u{0438}\u{0435}";
const MEDIA_KEYS_UNAVAILABLE_TEXT: &str = "\u{041C}\u{0435}\u{0434}\u{0438}\u{0430}-\u{043A}\u{043B}\u{0430}\u{0432}\u{0438}\u{0448}\u{0438} \u{043D}\u{0435}\u{0434}\u{043E}\u{0441}\u{0442}\u{0443}\u{043F}\u{043D}\u{044B}";
const MEDIA_KEYS_BUSY_TEXT: &str = "\u{041C}\u{0435}\u{0434}\u{0438}\u{0430}-\u{043A}\u{043B}\u{0430}\u{0432}\u{0438}\u{0448}\u{0438} \u{0437}\u{0430}\u{043D}\u{044F}\u{0442}\u{044B} \u{0434}\u{0440}\u{0443}\u{0433}\u{043E}\u{0439} \u{043F}\u{0440}\u{043E}\u{0433}\u{0440}\u{0430}\u{043C}\u{043C}\u{043E}\u{0439}";
const TRAY_UNAVAILABLE_TEXT: &str = "\u{0417}\u{043D}\u{0430}\u{0447}\u{043E}\u{043A} \u{0432} \u{0442}\u{0440}\u{0435}\u{0435} \u{043D}\u{0435}\u{0434}\u{043E}\u{0441}\u{0442}\u{0443}\u{043F}\u{0435}\u{043D}";
fn playlists_word(n: u64) -> &'static str {
    let mod10 = n % 10;
    let mod100 = n % 100;
    if mod10 == 1 && mod100 != 11 {
        "\u{043F}\u{043B}\u{0435}\u{0439}\u{043B}\u{0438}\u{0441}\u{0442}"
    } else if (2..=4).contains(&mod10) && !(12..=14).contains(&mod100) {
        "\u{043F}\u{043B}\u{0435}\u{0439}\u{043B}\u{0438}\u{0441}\u{0442}\u{0430}"
    } else {
        "\u{043F}\u{043B}\u{0435}\u{0439}\u{043B}\u{0438}\u{0441}\u{0442}\u{043E}\u{0432}"
    }
}

fn friendly_status(text: &str) -> String {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let lower = trimmed.to_lowercase();
    if lower.starts_with("\u{0441}\u{043E}\u{0445}\u{0440}\u{0430}\u{043D}\u{0435}\u{043D}\u{043E}") || lower.starts_with("\u{0441}\u{043E}\u{0445}\u{0440}\u{0430}\u{043D}\u{0435}\u{043D}\u{0438}\u{0435}") {
        return trimmed.to_string();
    }
    if lower.starts_with("\u{043C}\u{0435}\u{0434}\u{0438}\u{0430}-\u{043A}\u{043B}\u{0430}\u{0432}\u{0438}\u{0448}\u{0438} \u{043D}\u{0435}\u{0434}\u{043E}\u{0441}\u{0442}\u{0443}\u{043F}\u{043D}") {
        return MEDIA_KEYS_UNAVAILABLE_TEXT.to_string();
    }
    if lower.starts_with("\u{043C}\u{0435}\u{0434}\u{0438}\u{0430}-\u{043A}\u{043B}\u{0430}\u{0432}\u{0438}\u{0448}\u{0438} \u{0437}\u{0430}\u{043D}\u{044F}\u{0442}") {
        return MEDIA_KEYS_BUSY_TEXT.to_string();
    }
    if lower.starts_with("\u{0442}\u{0440}\u{0435}\u{0439}") && lower.contains("\u{043D}\u{0435}\u{0434}\u{043E}\u{0441}\u{0442}\u{0443}\u{043F}") {
        return TRAY_UNAVAILABLE_TEXT.to_string();
    }
    if lower.starts_with("\u{043E}\u{0448}\u{0438}\u{0431}\u{043A}\u{0430} \u{043E}\u{0431}\u{043D}\u{043E}\u{0432}\u{043B}\u{0435}\u{043D}\u{0438}\u{044F}") || lower.starts_with("\u{043D}\u{0435}\u{0442} \u{043F}\u{0440}\u{0430}\u{0432} \u{043D}\u{0430} \u{0437}\u{0430}\u{043F}\u{0438}\u{0441}\u{044C}") {
        return UPDATE_FAILED_TEXT.to_string();
    }
    if lower.starts_with("\u{043D}\u{0435} \u{0443}\u{0434}\u{0430}\u{043B}\u{043E}\u{0441}\u{044C} \u{0441}\u{043E}\u{0445}\u{0440}\u{0430}\u{043D}\u{0438}\u{0442}\u{044C}") {
        return SAVE_MP3_FAILED_TEXT.to_string();
    }
    if lower.starts_with("\u{043D}\u{0435} \u{0443}\u{0434}\u{0430}\u{043B}\u{043E}\u{0441}\u{044C} \u{0432}\u{043E}\u{0441}\u{043F}\u{0440}\u{043E}\u{0438}\u{0437}\u{0432}\u{0435}\u{0441}\u{0442}\u{0438}") {
        return PLAYBACK_FAILED_TEXT.to_string();
    }
    if (lower.contains("\u{0442}\u{043E}\u{043A}\u{0435}\u{043D}") || lower.contains("token") || lower.contains("authorization failed"))
        && (lower.contains("\u{0438}\u{0441}\u{0442}\u{0435}\u{043A}") || lower.contains("\u{043D}\u{0435} \u{043D}\u{0430}\u{0439}\u{0434}\u{0435}\u{043D}") || lower.contains("expired") || lower.contains("invalid"))
    {
        return SESSION_EXPIRED_TEXT.to_string();
    }
    if lower.contains("\u{043D}\u{0435}\u{0442} \u{0441}\u{043E}\u{0435}\u{0434}\u{0438}\u{043D}\u{0435}\u{043D}\u{0438}\u{044F}") || lower.contains("error sending request") || lower.contains("failed to lookup") || lower.contains("dns error") {
        return NO_CONNECTION_TEXT.to_string();
    }
    if lower.contains("\u{0442}\u{0430}\u{0439}\u{043C}\u{0430}\u{0443}\u{0442}") || lower.contains("timed out") || lower.contains("timeout") {
        return VK_SLOW_TEXT.to_string();
    }
    if lower.contains("\u{043A}\u{0430}\u{043F}\u{0447}") || lower.contains("captcha") {
        return VK_CAPTCHA_TEXT.to_string();
    }
    if lower.contains("vk api") || lower.contains("json") || lower.contains("http") || lower.contains("response") {
        if lower.contains("\u{0437}\u{0430}\u{0433}\u{0440}\u{0443}\u{0437}") {
            return LIST_LOAD_FAILED_TEXT.to_string();
        }
        return LOAD_FAILED_TEXT.to_string();
    }
    if lower.starts_with("ошибка запроса") {
        let playback = lower.contains("аудиоустройство") || lower.contains("(данные)");
        return if playback { PLAYBACK_FAILED_TEXT } else { LOAD_FAILED_TEXT }.to_string();
    }
    trimmed.to_string()
}

fn tracks_word(n: u64) -> &'static str {
    let mod10 = n % 10;
    let mod100 = n % 100;
    if mod10 == 1 && mod100 != 11 {
        "\u{0442}\u{0440}\u{0435}\u{043A}"
    } else if (2..=4).contains(&mod10) && !(12..=14).contains(&mod100) {
        "\u{0442}\u{0440}\u{0435}\u{043A}\u{0430}"
    } else {
        "\u{0442}\u{0440}\u{0435}\u{043A}\u{043E}\u{0432}"
    }
}
const TOP_BAR_H: f32 = 48.0;
const TOP_TAB_GAP: f32 = 2.0;
const TOP_MENU_SIZE: f32 = 28.0;
const PANEL_MARGIN_X: f32 = 16.0;
const PANEL_HEIGHT: f32 = 132.0;
const LOGIN_OPEN_LABEL: &str = "\u{41e}\u{442}\u{43a}\u{440}\u{44b}\u{442}\u{44c}\u{20}\u{56}\u{4b}";
const LOGIN_COPY_LABEL: &str = "\u{421}\u{43a}\u{43e}\u{43f}\u{438}\u{440}\u{43e}\u{432}\u{430}\u{442}\u{44c}\u{20}\u{441}\u{441}\u{44b}\u{43b}\u{43a}\u{443}";
const LOGIN_PASTE_LABEL: &str = "\u{412}\u{441}\u{442}\u{430}\u{432}\u{438}\u{442}\u{44c}";
const LOGIN_SUBMIT_LABEL: &str = "\u{412}\u{43e}\u{439}\u{442}\u{438}";
const LOGIN_LINK_HINT: &str = "\u{412}\u{441}\u{442}\u{430}\u{432}\u{44c}\u{20}\u{441}\u{441}\u{44b}\u{43b}\u{43a}\u{443}\u{20}\u{441}\u{44e}\u{434}\u{430}";
const LOGIN_REQUIRED_TEXT: &str = "\u{41d}\u{443}\u{436}\u{435}\u{43d}\u{20}\u{432}\u{445}\u{43e}\u{434}";
const LOGIN_STEP_CIRCLE: f32 = 24.0;
const LOGIN_STEP_GAP: f32 = 12.0;
const LOGIN_STEP_ROW_GAP: f32 = 8.0;
const LOGIN_PASTE_BUTTON_W: f32 = 96.0;
const LOGIN_CARD_ESTIMATE_H: f32 = 520.0;
const LOGIN_HEADING: &str = "\u{41f}\u{440}\u{438}\u{432}\u{435}\u{442}\u{2e}\u{20}\u{414}\u{430}\u{432}\u{430}\u{439}\u{20}\u{43f}\u{43e}\u{434}\u{43a}\u{43b}\u{44e}\u{447}\u{438}\u{43c}\u{20}\u{442}\u{432}\u{43e}\u{439}\u{20}\u{56}\u{4b}\u{2e}";
const LOGIN_SUBHEADING: &str = "\u{42d}\u{442}\u{43e}\u{20}\u{434}\u{435}\u{43b}\u{430}\u{435}\u{442}\u{441}\u{44f}\u{20}\u{43e}\u{434}\u{438}\u{43d}\u{20}\u{440}\u{430}\u{437}\u{2e}";
const LOGIN_STEP_ONE: &str = "\u{41d}\u{430}\u{436}\u{43c}\u{438}\u{20}\u{ab}\u{41e}\u{442}\u{43a}\u{440}\u{44b}\u{442}\u{44c}\u{20}\u{56}\u{4b}\u{bb}\u{20}\u{438}\u{20}\u{432}\u{43e}\u{439}\u{434}\u{438}\u{20}\u{432}\u{20}\u{430}\u{43a}\u{43a}\u{430}\u{443}\u{43d}\u{442}\u{2e}";
const LOGIN_STEP_TWO: &str = "\u{420}\u{430}\u{437}\u{440}\u{435}\u{448}\u{438}\u{20}\u{434}\u{43e}\u{441}\u{442}\u{443}\u{43f}\u{2e}\u{20}\u{41e}\u{442}\u{43a}\u{440}\u{43e}\u{435}\u{442}\u{441}\u{44f}\u{20}\u{43f}\u{443}\u{441}\u{442}\u{430}\u{44f}\u{20}\u{441}\u{442}\u{440}\u{430}\u{43d}\u{438}\u{446}\u{430}\u{2c}\u{20}\u{44d}\u{442}\u{43e}\u{20}\u{43d}\u{43e}\u{440}\u{43c}\u{430}\u{43b}\u{44c}\u{43d}\u{43e}\u{2e}";
const LOGIN_STEP_THREE: &str = "\u{421}\u{43a}\u{43e}\u{43f}\u{438}\u{440}\u{443}\u{439}\u{20}\u{430}\u{434}\u{440}\u{435}\u{441}\u{20}\u{44d}\u{442}\u{43e}\u{439}\u{20}\u{441}\u{442}\u{440}\u{430}\u{43d}\u{438}\u{446}\u{44b}\u{20}\u{446}\u{435}\u{43b}\u{438}\u{43a}\u{43e}\u{43c}\u{20}\u{28}\u{43}\u{74}\u{72}\u{6c}\u{2b}\u{4c}\u{2c}\u{20}\u{43f}\u{43e}\u{442}\u{43e}\u{43c}\u{20}\u{43}\u{74}\u{72}\u{6c}\u{2b}\u{43}\u{29}\u{20}\u{438}\u{20}\u{432}\u{441}\u{442}\u{430}\u{432}\u{44c}\u{20}\u{435}\u{433}\u{43e}\u{20}\u{441}\u{44e}\u{434}\u{430}\u{2e}";
const LOGIN_PRIVACY: &str = "\u{42d}\u{442}\u{430}\u{20}\u{441}\u{441}\u{44b}\u{43b}\u{43a}\u{430}\u{20}\u{440}\u{430}\u{431}\u{43e}\u{442}\u{430}\u{435}\u{442}\u{20}\u{43a}\u{430}\u{43a}\u{20}\u{43f}\u{430}\u{440}\u{43e}\u{43b}\u{44c}\u{2e}\u{20}\u{41d}\u{438}\u{43a}\u{43e}\u{43c}\u{443}\u{20}\u{435}\u{451}\u{20}\u{43d}\u{435}\u{20}\u{43e}\u{442}\u{43f}\u{440}\u{430}\u{432}\u{43b}\u{44f}\u{439}\u{2e}\u{20}\u{41f}\u{43b}\u{435}\u{435}\u{440}\u{20}\u{445}\u{440}\u{430}\u{43d}\u{438}\u{442}\u{20}\u{435}\u{451}\u{20}\u{442}\u{43e}\u{43b}\u{44c}\u{43a}\u{43e}\u{20}\u{443}\u{20}\u{442}\u{435}\u{431}\u{44f}\u{20}\u{43d}\u{430}\u{20}\u{43a}\u{43e}\u{43c}\u{43f}\u{44c}\u{44e}\u{442}\u{435}\u{440}\u{435}\u{2c}\u{20}\u{432}\u{20}\u{445}\u{440}\u{430}\u{43d}\u{438}\u{43b}\u{438}\u{449}\u{435}\u{20}\u{43f}\u{430}\u{440}\u{43e}\u{43b}\u{435}\u{439}\u{20}\u{57}\u{69}\u{6e}\u{64}\u{6f}\u{77}\u{73}\u{2e}\u{20}\u{412}\u{44b}\u{439}\u{442}\u{438}\u{20}\u{43c}\u{43e}\u{436}\u{43d}\u{43e}\u{20}\u{432}\u{20}\u{43b}\u{44e}\u{431}\u{43e}\u{439}\u{20}\u{43c}\u{43e}\u{43c}\u{435}\u{43d}\u{442}\u{2e}";
const LOGIN_DISCLAIMER: &str = "\u{421}\u{43f}\u{43e}\u{441}\u{43e}\u{431}\u{20}\u{43d}\u{435}\u{43e}\u{444}\u{438}\u{446}\u{438}\u{430}\u{43b}\u{44c}\u{43d}\u{44b}\u{439}\u{3a}\u{20}\u{56}\u{4b}\u{20}\u{43c}\u{43e}\u{436}\u{435}\u{442}\u{20}\u{435}\u{433}\u{43e}\u{20}\u{437}\u{430}\u{43a}\u{440}\u{44b}\u{442}\u{44c}\u{20}\u{438}\u{43b}\u{438}\u{20}\u{43f}\u{43e}\u{43f}\u{440}\u{43e}\u{441}\u{438}\u{442}\u{44c}\u{20}\u{43f}\u{43e}\u{434}\u{442}\u{432}\u{435}\u{440}\u{434}\u{438}\u{442}\u{44c}\u{20}\u{432}\u{445}\u{43e}\u{434}\u{2e}\u{20}\u{415}\u{441}\u{43b}\u{438}\u{20}\u{441}\u{441}\u{44b}\u{43b}\u{43a}\u{430}\u{20}\u{43f}\u{435}\u{440}\u{435}\u{441}\u{442}\u{430}\u{43b}\u{430}\u{20}\u{440}\u{430}\u{431}\u{43e}\u{442}\u{430}\u{442}\u{44c}\u{2c}\u{20}\u{43f}\u{440}\u{43e}\u{441}\u{442}\u{43e}\u{20}\u{43f}\u{440}\u{43e}\u{439}\u{434}\u{438}\u{20}\u{448}\u{430}\u{433}\u{438}\u{20}\u{437}\u{430}\u{43d}\u{43e}\u{432}\u{43e}\u{2e}";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    MyMusic,
    Playlists,
    Search,
    Recommendations,
    Recent,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum QueueSource {
    MyMusic,
    Playlist,
    Search,
    Recommendations,
    Recent,
}

fn selection_after_switch(from: Tab, to: Tab, selected: Option<usize>) -> Option<usize> {
    if from == to { selected } else { None }
}

fn push_live_recent(list: &mut Vec<Track>, track: &Track) {
    list.retain(|t| TrackId::from_track(t) != TrackId::from_track(track));
    list.insert(0, track.clone());
    list.truncate(storage::RECENT_MAX);
}

fn is_recent_halt_error(err: &anyhow::Error) -> bool {
    api::is_auth_error(err)
        || err.chain().any(|c| c.downcast_ref::<api::VkApiError>().map(|e| e.code == 6 || e.code == 9).unwrap_or(false))
        || format!("{err:#}").contains("\u{043A}\u{0430}\u{043F}\u{0447}\u{0443}")
}

fn merge_resolved_recent(list: &mut [Track], resolved: &[Track]) -> usize {
    let mut merged = 0;
    for r in resolved {
        let Some(url) = r.url.as_deref().filter(|u| !u.trim().is_empty()) else { continue; };
        let Some(t) = list.iter_mut().find(|t| TrackId::from_track(t) == TrackId::from_track(r)) else { continue; };
        if t.url.is_some() { continue; }
        t.url = Some(url.to_string());
        t.cover_small = r.cover_small.clone();
        t.cover_medium = r.cover_medium.clone();
        merged += 1;
    }
    merged
}

fn should_toggle_mute(m_pressed: bool, wants_keyboard: bool) -> bool {
    m_pressed && !wants_keyboard
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
struct TrackId {
    owner_id: i64,
    id: i64,
}

impl TrackId {
    fn from_track(t: &Track) -> Self {
        Self { owner_id: t.owner_id, id: t.id }
    }
}

#[derive(Clone, PartialEq, Eq)]
struct ShuffleQueueKey {
    source: QueueSource,
    playlist: Option<(i64, i64)>,
    search_query: Option<String>,
    filter: String,
}

#[derive(Clone, Copy)]
struct Xorshift64(u64);

impl Xorshift64 {
    fn from_seed(seed: u64) -> Self {
        Self(if seed == 0 { 0x9E3779B97F4A7C15 } else { seed })
    }

    fn from_time() -> Self {
        let nanos = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(1);
        Self::from_seed(nanos)
    }

    fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
}

fn pick_shuffle_id(
    candidates: &[TrackId],
    played: &HashSet<TrackId>,
    rng: &mut Xorshift64,
    excluded: Option<TrackId>,
) -> Option<TrackId> {
    let mut pool: Vec<TrackId> = Vec::new();
    let mut seen: HashSet<TrackId> = HashSet::new();
    for &tid in candidates {
        if played.contains(&tid) || excluded == Some(tid) { continue; }
        if seen.insert(tid) { pool.push(tid); }
    }
    if pool.is_empty() { return None; }
    let idx = (rng.next_u64() % pool.len() as u64) as usize;
    Some(pool[idx])
}

#[derive(Clone, Debug)]
enum AddState {
    Idle,
    Running,
    Done,
    Error(String),
}

#[derive(Clone, Debug)]
enum DeleteState {
    Idle,
    Confirm,
    Running,
}

#[derive(Clone, Debug)]
struct PlaylistView {
    owner_id: i64,
    id: i64,
    access_key: Option<String>,
    title: String,
    count: Option<u64>,
    cover_small: Option<String>,
    cover_medium: Option<String>,
}

impl PlaylistView {
    fn from_api(p: api::Playlist) -> Self {
        Self {
            owner_id: p.owner_id,
            id: p.id,
            access_key: p.access_key,
            title: p.title,
            count: p.count,
            cover_small: p.cover_small,
            cover_medium: p.cover_medium,
        }
    }
}

struct NowPlaying {
    artist: String,
    title: String,
    base_secs: f64,
    started_at: Option<Instant>,
    duration_secs: Option<u64>,
    paused: bool,
    track_id: Option<TrackId>,
}

impl NowPlaying {
    fn position_secs(&self) -> u64 {
        let mut pos = self.base_secs;
        if !self.paused
            && let Some(started) = self.started_at {
                pos += started.elapsed().as_secs_f64();
            }
        if let Some(dur) = self.duration_secs {
            pos = pos.min(dur as f64);
        }
        if pos < 0.0 { 0 } else { pos as u64 }
    }

    fn time_until_next_sec(&self) -> Duration {
        let mut pos = self.base_secs;
        if !self.paused
            && let Some(started) = self.started_at {
                pos += started.elapsed().as_secs_f64();
            }
        if let Some(dur) = self.duration_secs
            && pos >= dur as f64 {
                return Duration::from_secs(1);
            }
        let wait = (1.0 - pos.fract().clamp(0.0, 0.999_999)).max(0.02) + 0.015;
        Duration::from_secs_f64(wait)
    }
}

#[derive(Clone, Copy)]
enum TransportIcon {
    Prev,
    Play,
    Pause,
    Next,
}

#[derive(Clone, Copy)]
enum ModeIcon {
    Shuffle,
    Repeat,
    RepeatOne,
}

fn paint_bar(
    painter: &egui::Painter,
    rail: egui::Rect,
    fraction: f32,
    fill_color: egui::Color32,
    handle: bool,
) {
    if rail.width() <= 0.0 { return; }
    let value = fraction.clamp(0.0, 1.0);
    let fill_x = rail.min.x + rail.width() * value;
    let r = egui::CornerRadius::same(((rail.height() * 0.5).ceil() as u8).max(1));
    painter.rect_filled(rail, r, theme::HAIRLINE);
    if value > 0.0 {
        painter.rect_filled(
            rail.with_max_x(fill_x.max(rail.min.x + rail.height())),
            r,
            fill_color,
        );
    }
    if handle {
        let pos = egui::pos2(fill_x, rail.center().y);
        painter.circle_filled(pos, 7.0, theme::DECK);
        painter.circle_filled(pos, 5.0, fill_color);
    }
}

fn track_caption(artist: &str, title: &str) -> String {
    if artist.is_empty() { title.to_string() } else { format!("{artist} \u{2014} {title}") }
}

#[derive(Debug, PartialEq)]
struct PlayerLayout {
    cover: egui::Rect,
    text: egui::Rect,
    seek: egui::Rect,
    speaker: egui::Rect,
    volume: egui::Rect,
    buttons: egui::Pos2,
}

fn player_layout(content: egui::Rect) -> PlayerLayout {
    let top = content.min.y;
    let cover = egui::Rect::from_min_size(egui::pos2(content.min.x, top + 8.0), egui::vec2(62.0, 62.0));
    let volume = egui::Rect::from_min_size(egui::pos2(content.max.x - 128.0, top + 17.0), egui::vec2(88.0, 20.0));
    let speaker = egui::Rect::from_center_size(egui::pos2(volume.min.x - 21.0, volume.center().y), egui::vec2(26.0, 26.0));
    let text = egui::Rect::from_min_max(
        egui::pos2(cover.max.x + 12.0, top + 14.0),
        egui::pos2((speaker.min.x - 12.0).max(cover.max.x + 60.0), top + 54.0),
    );
    let seek = egui::Rect::from_min_max(
        egui::pos2(content.min.x + 54.0, top + 106.0),
        egui::pos2((content.max.x - 54.0).max(content.min.x + 94.0), top + 122.0),
    );
    PlayerLayout { cover, text, seek, speaker, volume, buttons: egui::pos2(content.center().x, top + 77.0) }
}

fn filter_indices(tracks: &[Track], query: &str) -> Vec<usize> {
    let q = query.trim().to_lowercase();
    tracks.iter().enumerate()
        .filter(|(_, t)| q.is_empty() || format!("{} - {}", t.artist, t.title).to_lowercase().contains(&q))
        .map(|(i, _)| i)
        .collect()
}

fn action_error_text(action: &str, msg: &str) -> String {
    let text = friendly_status(msg);
    let known = [NO_CONNECTION_TEXT, VK_SLOW_TEXT, VK_CAPTCHA_TEXT, SESSION_EXPIRED_TEXT];
    if known.contains(&text.as_str()) { text } else { action.to_string() }
}

fn playlist_grid(width: f32) -> (usize, f32) {
    let columns = (((width + GRID_GAP) / (GRID_MIN_CARD + GRID_GAP)) as usize).clamp(1, GRID_MAX_COLUMNS);
    let card = (width - GRID_GAP * (columns - 1) as f32) / columns as f32;
    (columns, card.max(0.0))
}

fn measure_label_width(ui: &egui::Ui, text: &str, font: egui::FontId) -> f32 {
    ui.painter().layout_no_wrap(text.to_owned(), font, theme::TEXT).rect.width()
}

fn draw_heartbeat(painter: &egui::Painter, rect: egui::Rect, color: egui::Color32) {
    let sx = rect.width() / 20.0;
    let sy = rect.height() / 20.0;
    let y = rect.center().y;
    let x = rect.min.x;
    let point = |px: f32, py: f32| egui::pos2(x + px * sx, y + py * sy);
    let pts = vec![
        point(0.0, 0.0),
        point(3.0, 0.0),
        point(5.5, -5.0),
        point(8.0, 4.0),
        point(10.5, 0.0),
        point(13.5, 0.0),
        point(16.0, -5.0),
        point(18.5, 4.0),
        point(20.0, 0.0),
    ];
    let first = pts[0];
    let last = pts[pts.len() - 1];
    painter.line(pts, egui::epaint::PathStroke::new(1.6 * sy, color));
    painter.circle_filled(first, 0.8 * sy, color);
    painter.circle_filled(last, 0.8 * sy, color);
}

fn draw_brand_mark(painter: &egui::Painter, rect: egui::Rect) {
    draw_heartbeat(painter, rect, theme::ACCENT);
}

#[derive(Clone, Copy)]
enum EmptyIcon {
    Music,
    Search,
}

fn draw_note(painter: &egui::Painter, rect: egui::Rect, color: egui::Color32) {
    let s = rect.width().min(rect.height());
    let c = rect.center();
    let head = egui::pos2(c.x - s * 0.08, c.y + s * 0.14);
    let head_r = s * 0.105;
    painter.circle_filled(head, head_r, color);
    let stem_x = head.x + head_r - 0.8;
    let stem_top = c.y - s * 0.20;
    painter.line_segment([egui::pos2(stem_x, head.y), egui::pos2(stem_x, stem_top)], egui::Stroke::new(2.0, color));
    painter.line_segment(
        [egui::pos2(stem_x, stem_top), egui::pos2(stem_x + s * 0.16, stem_top + s * 0.07)],
        egui::Stroke::new(3.0, color),
    );
}

fn draw_empty_state(ui: &mut egui::Ui, rect: egui::Rect, icon: EmptyIcon, main: &str, sub: Option<&str>) {
    let painter = ui.painter_at(rect);
    let center_x = rect.center().x;
    let center_y = rect.min.y + rect.height() * 0.4;
    let tile = egui::Rect::from_center_size(egui::pos2(center_x, center_y - 30.0), egui::vec2(56.0, 56.0));
    painter.rect_filled(tile, egui::CornerRadius::same(theme::RADIUS_MD), theme::SURFACE);
    match icon {
        EmptyIcon::Music => draw_note(&painter, tile, theme::MUTED),
        EmptyIcon::Search => draw_magnifier(&painter, tile.center(), 2.0),
    }
    painter.text(
        egui::pos2(center_x, center_y + 12.0),
        egui::Align2::CENTER_CENTER,
        main,
        theme::semibold_font(15.5),
        theme::TEXT,
    );
    if let Some(sub) = sub {
        painter.text(
            egui::pos2(center_x, center_y + 34.0),
            egui::Align2::CENTER_CENTER,
            sub,
            egui::FontId::proportional(12.5),
            theme::MUTED,
        );
    }
}

fn draw_error_state(ui: &mut egui::Ui, rect: egui::Rect, id: &str, main: &str, sub: &str) -> bool {
    let center_x = rect.center().x;
    let center_y = rect.min.y + rect.height() * 0.4;
    let tile = egui::Rect::from_center_size(egui::pos2(center_x, center_y - 30.0), egui::vec2(56.0, 56.0));
    let painter = ui.painter_at(rect);
    painter.rect_filled(tile, egui::CornerRadius::same(theme::RADIUS_MD), theme::warn_alpha(20));
    painter.rect_stroke(
        tile,
        egui::CornerRadius::same(theme::RADIUS_MD),
        egui::Stroke::new(1.0, theme::warn_alpha(70)),
        egui::StrokeKind::Inside,
    );
    let c = tile.center();
    painter.line_segment(
        [egui::pos2(c.x, c.y - 9.0), egui::pos2(c.x, c.y + 3.0)],
        egui::Stroke::new(2.4, theme::WARN),
    );
    painter.circle_filled(egui::pos2(c.x, c.y + 9.0), 1.6, theme::WARN);
    painter.text(
        egui::pos2(center_x, center_y + 12.0),
        egui::Align2::CENTER_CENTER,
        main,
        theme::semibold_font(15.5),
        theme::TEXT,
    );
    painter.text(
        egui::pos2(center_x, center_y + 34.0),
        egui::Align2::CENTER_CENTER,
        sub,
        egui::FontId::proportional(12.5),
        theme::MUTED,
    );
    let retry_rect = egui::Rect::from_center_size(egui::pos2(center_x, center_y + 70.0), egui::vec2(112.0, 32.0));
    primary_pill_button(ui, retry_rect, id, RETRY_LABEL)
}

fn draw_skeleton_rows(ui: &mut egui::Ui, rect: egui::Rect, row_h: f32) {
    let painter = ui.painter_at(rect);
    let widths = [0.42, 0.55, 0.34, 0.48, 0.30, 0.52, 0.38, 0.50, 0.33];
    let sub_widths = [0.24, 0.27, 0.21, 0.26, 0.20, 0.30, 0.23, 0.25, 0.22];
    let card_left = rect.min.x + ROW_SIDE_INSET;
    let cover_left = card_left + ROW_COVER_LEFT;
    let cover_size = 40.0;
    let duration_right = rect.max.x - ROW_SIDE_INSET - 8.0;
    let duration_w = 46.0;
    let text_left = cover_left + cover_size + 8.0;
    let text_w = (duration_right - duration_w - 40.0 - text_left).max(80.0);
    for i in 0..9 {
        let cy = rect.min.y + (row_h + ui.spacing().item_spacing.y) * i as f32 + row_h * 0.5;
        painter.rect_filled(
            egui::Rect::from_center_size(egui::pos2(card_left + ROW_INDEX_W * 0.5, cy), egui::vec2(14.0, 8.0)),
            egui::CornerRadius::same(4),
            theme::SURFACE,
        );
        painter.rect_filled(
            egui::Rect::from_center_size(egui::pos2(cover_left + cover_size * 0.5, cy), egui::vec2(cover_size, cover_size)),
            egui::CornerRadius::same(theme::RADIUS_SM),
            theme::SURFACE_HIGH,
        );
        painter.rect_filled(
            egui::Rect::from_min_size(egui::pos2(text_left, cy - 11.0), egui::vec2(text_w * widths[i % widths.len()], 10.0)),
            egui::CornerRadius::same(4),
            theme::SURFACE,
        );
        painter.rect_filled(
            egui::Rect::from_min_size(egui::pos2(text_left, cy + 5.0), egui::vec2(text_w * sub_widths[i % sub_widths.len()], 8.0)),
            egui::CornerRadius::same(4),
            theme::SURFACE,
        );
        painter.rect_filled(
            egui::Rect::from_center_size(egui::pos2(duration_right - duration_w * 0.5, cy), egui::vec2(duration_w, 8.0)),
            egui::CornerRadius::same(4),
            theme::SURFACE,
        );
    }
}

fn status_is_error(text: &str) -> bool {
    let friendly = friendly_status(text);
    let lower = friendly.to_lowercase();
    friendly == VK_CAPTCHA_TEXT
        || friendly == SESSION_EXPIRED_TEXT
        || text.contains(FILTER_AUTOLOAD_ERROR_TEXT)
        || text.contains(PLAYER_CHANNEL_CLOSED_TEXT)
        || lower.contains("\u{043e}\u{0448}\u{0438}\u{0431}\u{043a}\u{0430}")
        || lower.contains("\u{043d}\u{0435}\u{0434}\u{043e}\u{0441}\u{0442}\u{0443}\u{043f}")
        || lower.contains("\u{0438}\u{0441}\u{0442}\u{0451}\u{043a}")
        || lower.contains("\u{043d}\u{0435} \u{0443}\u{0434}\u{0430}\u{043b}")
        || lower.contains("\u{043d}\u{0435} \u{0437}\u{0430}\u{0433}\u{0440}\u{0443}\u{0437}")
        || lower.contains("\u{043d}\u{0435}\u{0442} \u{0434}\u{043e}\u{0441}\u{0442}\u{0443}\u{043f}\u{043d}\u{043e}\u{0433}\u{043e}")
        || lower.contains("\u{043d}\u{0435}\u{0442} \u{043f}\u{043e}\u{0434}\u{043a}\u{043b}\u{044e}\u{0447}\u{0435}\u{043d}\u{0438}\u{044f}")
        || lower.contains("\u{043d}\u{0435} \u{043e}\u{0442}\u{0432}\u{0435}\u{0447}\u{0430}\u{0435}\u{0442}")
}

fn draw_magnifier(painter: &egui::Painter, center: egui::Pos2, scale: f32) {
    let stroke = egui::Stroke::new(ICON_STROKE * scale.sqrt(), theme::MUTED);
    painter.circle_stroke(center - egui::vec2(1.5, 1.5) * scale, 4.5 * scale, stroke);
    painter.line_segment([center + egui::vec2(1.7, 1.7) * scale, center + egui::vec2(6.0, 6.0) * scale], stroke);
}

fn draw_clear_cross(painter: &egui::Painter, center: egui::Pos2, color: egui::Color32) {
    painter.line_segment(
        [egui::pos2(center.x - 4.0, center.y - 4.0), egui::pos2(center.x + 4.0, center.y + 4.0)],
        egui::Stroke::new(1.5, color),
    );
    painter.line_segment(
        [egui::pos2(center.x + 4.0, center.y - 4.0), egui::pos2(center.x - 4.0, center.y + 4.0)],
        egui::Stroke::new(1.5, color),
    );
}

fn draw_menu_dots(painter: &egui::Painter, center: egui::Pos2, hovered: bool) {
    let color = if hovered { theme::TEXT } else { theme::MUTED };
    for dx in [-6.0, 0.0, 6.0] {
        painter.circle_filled(egui::pos2(center.x + dx, center.y), 1.8, color);
    }
}

fn text_tab(ui: &mut egui::Ui, rect: egui::Rect, id: &str, label: &str, font: egui::FontId, active: bool) -> bool {
    let resp = ui.interact(rect, ui.make_persistent_id(id), egui::Sense::click());
    let hovered = resp.hovered();
    let painter = ui.painter();
    let lit = hovered || resp.has_focus();
    if active {
        let line = egui::Rect::from_min_max(egui::pos2(rect.min.x + 9.0, rect.max.y - 3.0), egui::pos2(rect.max.x - 9.0, rect.max.y - 0.5));
        painter.rect_filled(line, egui::CornerRadius::same(1), theme::ACCENT);
    }
    if lit {
        painter.rect_filled(rect.shrink2(egui::vec2(0.0, 5.0)), egui::CornerRadius::same(theme::RADIUS_SM), theme::HOVER);
    }
    let color = if active || lit { theme::TEXT } else { theme::MUTED };
    painter.text(rect.center(), egui::Align2::CENTER_CENTER, label, font, color);
    if hovered {
        resp.clone().on_hover_cursor(egui::CursorIcon::PointingHand);
    }
    resp.clicked()
}

fn styled_search_field(ui: &mut egui::Ui, rect: egui::Rect, value: &mut String, id: egui::Id, hint: &'static str) -> egui::Response {
    let radius = egui::CornerRadius::same(10);
    ui.painter().rect_filled(rect, radius, theme::SURFACE);
    let has_value = !value.is_empty();
    let right_pad = if has_value { 34.0 } else { 12.0 };
    let text_rect = egui::Rect::from_min_max(
        egui::pos2(rect.min.x + 30.0, rect.min.y),
        egui::pos2(rect.max.x - right_pad, rect.max.y),
    );
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(text_rect).layout(egui::Layout::left_to_right(egui::Align::Center)));
    child.set_min_height(rect.height());
    let resp = child.add(
        egui::TextEdit::singleline(value)
            .id(id)
            .frame(egui::Frame::NONE)
            .desired_width(text_rect.width())
            .hint_text(egui::RichText::new(hint).color(theme::MUTED)),
    );
    let focused = resp.has_focus();
    ui.painter().rect_stroke(
        rect,
        radius,
        if focused { egui::Stroke::new(2.0, theme::ACCENT) } else { egui::Stroke::new(1.0, if resp.hovered() { theme::HAIRLINE } else { theme::BORDER }) },
        egui::StrokeKind::Inside,
    );
    draw_magnifier(ui.painter(), egui::pos2(rect.min.x + 16.0, rect.center().y), 1.0);
    if has_value {
        let clear_rect = egui::Rect::from_center_size(egui::pos2(rect.max.x - 16.0, rect.center().y), egui::vec2(24.0, 24.0));
        let clear_resp = ui.interact(clear_rect, id.with("clear"), egui::Sense::click()).on_hover_text(CLEAR_TOOLTIP);
        let hovered = clear_resp.hovered();
        if hovered {
            ui.painter().rect_filled(clear_rect, egui::CornerRadius::same(7), theme::SURFACE_HIGH);
            clear_resp.clone().on_hover_cursor(egui::CursorIcon::PointingHand);
        }
        draw_clear_cross(ui.painter(), clear_rect.center(), if hovered { theme::TEXT } else { theme::MUTED });
        if clear_resp.clicked() {
            value.clear();
            resp.request_focus();
        }
    }
    resp
}

fn ghost_pill_button(ui: &mut egui::Ui, rect: egui::Rect, id: &str, label: &str) -> bool {
    let resp = ui.interact(rect, ui.make_persistent_id(id), egui::Sense::click());
    let hovered = resp.hovered();
    let radius = egui::CornerRadius::same(theme::RADIUS_ROW);
    let painter = ui.painter();
    painter.rect_filled(rect, radius, if hovered { theme::HOVER } else { theme::SURFACE });
    painter.rect_stroke(
        rect,
        radius,
        egui::Stroke::new(1.0, if hovered { theme::HAIRLINE } else { theme::BORDER }),
        egui::StrokeKind::Inside,
    );
    painter.text(rect.center(), egui::Align2::CENTER_CENTER, label, theme::semibold_font(12.5), if hovered { theme::TEXT } else { theme::TEXT_SOFT });
    if hovered {
        resp.clone().on_hover_cursor(egui::CursorIcon::PointingHand);
    }
    resp.clicked()
}

fn primary_pill_button(ui: &mut egui::Ui, rect: egui::Rect, id: &str, label: &str) -> bool {
    let resp = ui.interact(rect, ui.make_persistent_id(id), egui::Sense::click());
    let hovered = resp.hovered();
    let pressed = resp.is_pointer_button_down_on();
    let radius = egui::CornerRadius::same(theme::RADIUS_ROW);
    let painter = ui.painter();
    let fill = if pressed { theme::ACCENT_PRESSED } else if hovered { theme::ACCENT_HOVER } else { theme::ACCENT };
    painter.rect_filled(rect, radius, fill);
    painter.text(rect.center(), egui::Align2::CENTER_CENTER, label, theme::semibold_font(12.5), theme::ACCENT_ON);
    if hovered {
        resp.clone().on_hover_cursor(egui::CursorIcon::PointingHand);
    }
    resp.clicked()
}

fn confirm_pill_button(ui: &mut egui::Ui, rect: egui::Rect, id: &str, label: &str, primary: bool) -> bool {
    let resp = ui.interact(rect, ui.make_persistent_id(id), egui::Sense::click());
    let hovered = resp.hovered();
    let radius = egui::CornerRadius::same(theme::RADIUS_SM);
    let painter = ui.painter();
    let (fill, text) = if primary {
        (if hovered { theme::ACCENT_HOVER } else { theme::ACCENT }, theme::ACCENT_ON)
    } else {
        (if hovered { theme::HOVER } else { theme::SURFACE }, if hovered { theme::TEXT } else { theme::MUTED })
    };
    painter.rect_filled(rect, radius, fill);
    if !primary {
        painter.rect_stroke(
            rect,
            radius,
            egui::Stroke::new(1.0, if hovered { theme::HAIRLINE } else { theme::BORDER }),
            egui::StrokeKind::Inside,
        );
    }
    painter.text(rect.center(), egui::Align2::CENTER_CENTER, label, theme::semibold_font(11.5), text);
    if hovered {
        resp.clone().on_hover_cursor(egui::CursorIcon::PointingHand);
    }
    resp.clicked()
}

fn back_pill_button(ui: &mut egui::Ui, rect: egui::Rect, id: &str, label: &str) -> bool {
    let resp = ui.interact(rect, ui.make_persistent_id(id), egui::Sense::click());
    let hovered = resp.hovered();
    let radius = egui::CornerRadius::same(theme::RADIUS_ROW);
    let painter = ui.painter();
    painter.rect_filled(rect, radius, if hovered { theme::HOVER } else { theme::SURFACE });
    painter.rect_stroke(
        rect,
        radius,
        egui::Stroke::new(1.0, if hovered { theme::HAIRLINE } else { theme::BORDER }),
        egui::StrokeKind::Inside,
    );
    let arrow_center = egui::pos2(rect.min.x + 14.0, rect.center().y);
    let color = if hovered { theme::TEXT } else { theme::TEXT_SOFT };
    painter.line(vec![
        egui::pos2(arrow_center.x + 3.0, arrow_center.y - 4.5),
        egui::pos2(arrow_center.x - 1.5, arrow_center.y),
        egui::pos2(arrow_center.x + 3.0, arrow_center.y + 4.5),
    ], egui::Stroke::new(ICON_STROKE, color));
    painter.text(
        egui::pos2(arrow_center.x + 7.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        theme::semibold_font(12.5),
        color,
    );
    if hovered {
        resp.clone().on_hover_cursor(egui::CursorIcon::PointingHand);
    }
    resp.clicked()
}

fn draw_step_circle(ui: &mut egui::Ui, rect: egui::Rect, number: usize) {
    let painter = ui.painter();
    let radius = rect.width() * 0.5;
    painter.circle_filled(rect.center(), radius, theme::ACCENT_DIM);
    painter.circle_stroke(rect.center(), radius, egui::Stroke::new(1.0, theme::ACCENT));
    painter.text(rect.center(), egui::Align2::CENTER_CENTER, number.to_string(), theme::mono_font(12.0), theme::ACCENT);
}

fn login_step_row(ui: &mut egui::Ui, number: usize, text: &str) {
    ui.horizontal(|ui| {
        let (circle_rect, _) = ui.allocate_exact_size(egui::vec2(LOGIN_STEP_CIRCLE, LOGIN_STEP_CIRCLE), egui::Sense::hover());
        draw_step_circle(ui, circle_rect, number);
        ui.add_space(LOGIN_STEP_GAP);
        ui.add(egui::Label::new(egui::RichText::new(text).color(theme::TEXT)).selectable(false).wrap());
    });
}

fn styled_login_field(ui: &mut egui::Ui, rect: egui::Rect, id: egui::Id, value: &mut String, hint: &'static str, password: bool) -> egui::Response {
    let radius = egui::CornerRadius::same(10);
    ui.painter().rect_filled(rect, radius, theme::SURFACE);
    let text_rect = rect.shrink2(egui::vec2(10.0, 0.0));
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(text_rect).layout(egui::Layout::left_to_right(egui::Align::Center)));
    child.set_min_height(rect.height());
    let resp = child.scope(|ui| {
        ui.visuals_mut().widgets.hovered.bg_stroke = egui::Stroke::NONE;
        ui.add(
            egui::TextEdit::singleline(value)
                .id(id)
                .frame(egui::Frame::NONE)
                .desired_width(text_rect.width())
                .hint_text(egui::RichText::new(hint).color(theme::MUTED))
                .password(password),
        )
    }).inner;
    let focused = resp.has_focus();
    ui.painter().rect_stroke(
        rect,
        radius,
        if focused { egui::Stroke::new(2.0, theme::ACCENT) } else { egui::Stroke::new(1.0, if resp.hovered() { theme::HAIRLINE } else { theme::BORDER }) },
        egui::StrokeKind::Inside,
    );
    resp
}

fn draw_playing_marker(ui: &egui::Ui, rect: egui::Rect, paused: bool) {
    let painter = ui.painter();
    let center = rect.center();
    if paused {
        for dx in [-3.0, 3.0] {
            let bar = egui::Rect::from_center_size(egui::pos2(center.x + dx, center.y), egui::vec2(2.6, 11.0));
            painter.rect_filled(bar, egui::CornerRadius::same(1), theme::PLAYING);
        }
        return;
    }
    let bar_w = 2.6;
    let gap = 2.8;
    let heights = [8.0, 13.5, 10.0];
    let total_w = heights.len() as f32 * bar_w + (heights.len() as f32 - 1.0) * gap;
    let start_x = center.x - total_w * 0.5;
    for (i, h) in heights.iter().enumerate() {
        let bar = egui::Rect::from_center_size(
            egui::pos2(start_x + bar_w * 0.5 + i as f32 * (bar_w + gap), center.y),
            egui::vec2(bar_w, *h),
        );
        painter.rect_filled(bar, egui::CornerRadius::same(1), theme::PLAYING);
    }
}

fn transport_button(ui: &mut egui::Ui, rect: egui::Rect, id: &str, icon: TransportIcon, enabled: bool, tooltip: &str) -> bool {
    let resp = ui.interact(rect, ui.make_persistent_id(id), egui::Sense::click());
    let hovered = resp.hovered() && enabled;
    let painter = ui.painter();
    let center = rect.center();
    let is_primary = matches!(icon, TransportIcon::Play | TransportIcon::Pause);
    if is_primary {
        if enabled {
            let r = rect.width() * 0.5;
            let fill = if resp.is_pointer_button_down_on() { theme::ACCENT_PRESSED } else if hovered || resp.has_focus() { theme::ACCENT_HOVER } else { theme::ACCENT };
            painter.circle_filled(center, r, fill);
        } else {
            painter.circle_filled(center, rect.width() * 0.5, theme::SURFACE);
        }
    } else if hovered {
        painter.circle_filled(center, rect.width() * 0.5, theme::HOVER);
    }
    let color = if is_primary {
        if enabled { theme::ACCENT_ON } else { theme::FAINT }
    } else if hovered {
        theme::TEXT
    } else if enabled {
        theme::TEXT_SOFT
    } else {
        theme::FAINT
    };
    match icon {
        TransportIcon::Prev => {
            let r = 5.5;
            painter.rect_filled(egui::Rect::from_min_size(egui::pos2(center.x - r - 3.0, center.y - r), egui::vec2(2.2, r * 2.0)), egui::CornerRadius::same(1), color);
            painter.add(egui::Shape::convex_polygon(vec![
                egui::pos2(center.x + r - 0.5, center.y - r),
                egui::pos2(center.x + r - 0.5, center.y + r),
                egui::pos2(center.x - r + 1.0, center.y),
            ], color, egui::Stroke::NONE));
        }
        TransportIcon::Next => {
            let r = 5.5;
            painter.add(egui::Shape::convex_polygon(vec![
                egui::pos2(center.x - r + 0.5, center.y - r),
                egui::pos2(center.x - r + 0.5, center.y + r),
                egui::pos2(center.x + r - 1.0, center.y),
            ], color, egui::Stroke::NONE));
            painter.rect_filled(egui::Rect::from_min_size(egui::pos2(center.x + r + 0.8, center.y - r), egui::vec2(2.2, r * 2.0)), egui::CornerRadius::same(1), color);
        }
        TransportIcon::Play => {
            painter.add(egui::Shape::convex_polygon(vec![
                egui::pos2(center.x - 4.5, center.y - 7.5),
                egui::pos2(center.x - 4.5, center.y + 7.5),
                egui::pos2(center.x + 8.0, center.y),
            ], color, egui::Stroke::NONE));
        }
        TransportIcon::Pause => {
            painter.rect_filled(egui::Rect::from_center_size(egui::pos2(center.x - 4.0, center.y), egui::vec2(3.8, 14.0)), egui::CornerRadius::same(1), color);
            painter.rect_filled(egui::Rect::from_center_size(egui::pos2(center.x + 4.0, center.y), egui::vec2(3.8, 14.0)), egui::CornerRadius::same(1), color);
        }
    }
    let resp = resp.on_hover_text(tooltip);
    if hovered {
        resp.clone().on_hover_cursor(egui::CursorIcon::PointingHand);
    }
    resp.clicked() && enabled
}

fn draw_mode_icon(painter: &egui::Painter, center: egui::Pos2, icon: ModeIcon, active: bool) {
    let color = if active { theme::ACCENT } else { theme::MUTED };
    let stroke = egui::Stroke::new(1.5, color);
    let cx = center.x;
    let cy = center.y;
    match icon {
        ModeIcon::Shuffle => {
            painter.line(vec![
                egui::pos2(cx - 7.0, cy - 4.5),
                egui::pos2(cx - 3.0, cy - 4.5),
                egui::pos2(cx + 2.5, cy + 4.5),
                egui::pos2(cx + 6.5, cy + 4.5),
            ], stroke);
            painter.line(vec![
                egui::pos2(cx - 7.0, cy + 4.5),
                egui::pos2(cx - 3.0, cy + 4.5),
                egui::pos2(cx + 2.5, cy - 4.5),
                egui::pos2(cx + 6.5, cy - 4.5),
            ], stroke);
            painter.line(vec![
                egui::pos2(cx + 4.0, cy - 7.0),
                egui::pos2(cx + 7.0, cy - 4.5),
                egui::pos2(cx + 4.0, cy - 2.0),
            ], stroke);
            painter.line(vec![
                egui::pos2(cx + 4.0, cy + 2.0),
                egui::pos2(cx + 7.0, cy + 4.5),
                egui::pos2(cx + 4.0, cy + 7.0),
            ], stroke);
        }
        ModeIcon::Repeat | ModeIcon::RepeatOne => {
            painter.line(vec![
                egui::pos2(cx - 6.5, cy - 0.5),
                egui::pos2(cx - 6.5, cy - 3.0),
                egui::pos2(cx - 4.5, cy - 4.8),
                egui::pos2(cx + 6.0, cy - 4.8),
            ], stroke);
            painter.line(vec![
                egui::pos2(cx + 3.5, cy - 7.3),
                egui::pos2(cx + 6.5, cy - 4.8),
                egui::pos2(cx + 3.5, cy - 2.3),
            ], stroke);
            painter.line(vec![
                egui::pos2(cx + 6.5, cy + 0.5),
                egui::pos2(cx + 6.5, cy + 3.0),
                egui::pos2(cx + 4.5, cy + 4.8),
                egui::pos2(cx - 6.0, cy + 4.8),
            ], stroke);
            painter.line(vec![
                egui::pos2(cx - 3.5, cy + 2.3),
                egui::pos2(cx - 6.5, cy + 4.8),
                egui::pos2(cx - 3.5, cy + 7.3),
            ], stroke);
            if matches!(icon, ModeIcon::RepeatOne) {
                painter.text(egui::pos2(cx, cy), egui::Align2::CENTER_CENTER, "1", theme::semibold_font(8.5), color);
            }
        }
    }
}

fn mode_button(ui: &mut egui::Ui, rect: egui::Rect, id: &str, icon: ModeIcon, active: bool, tooltip: &str) -> bool {
    let resp = ui.interact(rect, ui.make_persistent_id(id), egui::Sense::click());
    let hovered = resp.hovered();
    let pill = rect.shrink(1.0);
    let radius = egui::CornerRadius::same((pill.width() * 0.5).round() as u8);
    if active {
        ui.painter().rect_filled(pill, radius, theme::accent_alpha(24));
    } else if hovered {
        ui.painter().rect_filled(pill, radius, theme::HOVER);
    }
    draw_mode_icon(ui.painter(), rect.center(), icon, active);
    let resp = resp.on_hover_text(tooltip);
    if hovered {
        resp.clone().on_hover_cursor(egui::CursorIcon::PointingHand);
    }
    resp.clicked()
}

fn draw_speaker(painter: &egui::Painter, center: egui::Pos2, muted: bool) {
    let color = if muted { theme::MUTED } else { theme::TEXT };
    painter.rect_filled(egui::Rect::from_center_size(egui::pos2(center.x - 5.0, center.y), egui::vec2(5.0, 8.0)), egui::CornerRadius::same(0), color);
    painter.add(egui::Shape::convex_polygon(vec![
        egui::pos2(center.x - 2.0, center.y - 4.0),
        egui::pos2(center.x + 3.0, center.y - 8.0),
        egui::pos2(center.x + 3.0, center.y + 8.0),
        egui::pos2(center.x - 2.0, center.y + 4.0),
    ], color, egui::Stroke::NONE));
    if muted {
        painter.line_segment([egui::pos2(center.x + 5.0, center.y - 4.0), egui::pos2(center.x + 11.0, center.y + 4.0)], egui::Stroke::new(ICON_STROKE, color));
        painter.line_segment([egui::pos2(center.x + 11.0, center.y - 4.0), egui::pos2(center.x + 5.0, center.y + 4.0)], egui::Stroke::new(ICON_STROKE, color));
    } else {
        painter.line(vec![
            egui::pos2(center.x + 4.0, center.y - 5.0),
            egui::pos2(center.x + 7.0, center.y - 3.0),
            egui::pos2(center.x + 8.0, center.y),
            egui::pos2(center.x + 7.0, center.y + 3.0),
            egui::pos2(center.x + 4.0, center.y + 5.0),
        ], (ICON_STROKE, color));
        painter.line(vec![
            egui::pos2(center.x + 4.0, center.y - 9.0),
            egui::pos2(center.x + 10.0, center.y - 5.0),
            egui::pos2(center.x + 12.0, center.y),
            egui::pos2(center.x + 10.0, center.y + 5.0),
            egui::pos2(center.x + 4.0, center.y + 9.0),
        ], (ICON_STROKE, color));
    }
}

fn draw_refresh_icon(painter: &egui::Painter, center: egui::Pos2, color: egui::Color32) {
    let r = 5.2;
    let start = -std::f32::consts::FRAC_PI_2 + 0.65;
    let end = start + std::f32::consts::PI * 1.55;
    let mut pts = Vec::with_capacity(14);
    for i in 0..=12 {
        let t = i as f32 / 12.0;
        let angle = start + (end - start) * t;
        pts.push(egui::pos2(center.x + angle.cos() * r, center.y + angle.sin() * r));
    }
    painter.line(pts.clone(), egui::Stroke::new(ICON_STROKE, color));
    let end_pt = *pts.last().unwrap();
    let prev = pts[pts.len() - 2];
    let dir = (end_pt - prev).normalized();
    let normal = egui::vec2(-dir.y, dir.x);
    painter.line(vec![
        end_pt + normal * 3.6,
        end_pt,
        end_pt - normal * 3.2 - dir * 1.6,
    ], egui::Stroke::new(ICON_STROKE, color));
}

fn draw_skeleton_grid(ui: &egui::Ui, rect: egui::Rect, columns: usize, card_w: f32) {
    let side = card_w - GRID_CARD_PAD * 2.0;
    let pitch = card_w - GRID_CARD_PAD + GRID_TEXT_H + GRID_GAP;
    let painter = ui.painter().with_clip_rect(rect);
    for row in 0..(rect.height() / pitch).ceil() as usize {
        for column in 0..columns {
            let min = rect.min + egui::vec2(
                LIST_SIDE_INSET + column as f32 * (card_w + GRID_GAP) + GRID_CARD_PAD,
                row as f32 * pitch + GRID_CARD_PAD,
            );
            let cover = egui::Rect::from_min_size(min, egui::vec2(side, side));
            let line = egui::Rect::from_min_size(min + egui::vec2(0.0, side + 9.0), egui::vec2(side * 0.7, 10.0));
            painter.rect_filled(cover, egui::CornerRadius::same(theme::RADIUS_SM), theme::SURFACE);
            painter.rect_filled(line, egui::CornerRadius::same(4), theme::SURFACE);
        }
    }
}

pub fn run_gui(env_token: Option<String>, env_ua: Option<String>, single_instance_listener: Option<std::net::TcpListener>) -> eframe::Result<()> {
    let (cmd_tx, cmd_rx) = std::sync::mpsc::channel::<PlayerCmd>();
    let (evt_tx, evt_rx) = std::sync::mpsc::channel::<PlayerEvent>();
    let (ui_evt_tx, ui_evt_rx) = std::sync::mpsc::channel::<UiEvent>();
    let window_icon = egui::IconData {
        rgba: include_bytes!("../assets/icon_256.rgba").to_vec(),
        width: 256,
        height: 256,
    };

    let mut options = eframe::NativeOptions::default();
    options.glow_options.vsync = true;
    let mut viewport = options
        .viewport
        .with_title(theme::APP_NAME)
        .with_icon(window_icon)
        .with_min_inner_size([640.0, 480.0]);
    if let Some((x, y, w, h)) = storage::load_window_geometry() {
        viewport = viewport
            .with_position([x, y])
            .with_inner_size([w.max(640.0), h.max(480.0)]);
    } else {
        viewport = viewport.with_inner_size([720.0, 640.0]);
    }
    options.viewport = viewport;
    eframe::run_native(
        theme::APP_NAME,
        options,
        Box::new(move |cc| {
            let ctx = cc.egui_ctx.clone();
            theme::apply(&ctx);
            ctx.set_fonts(theme::font_definitions(None, None));
            let (token, ua, from_saved) = resolve_startup_credentials(env_token, env_ua);
            let client_ua = ua.clone().unwrap_or_else(|| DEFAULT_ANDROID_UA.to_string());
            let client = api::build_client(&client_ua).unwrap_or_else(|_| reqwest::blocking::Client::new());
            crate::player::spawn_player_worker(client, cmd_rx, evt_tx, ctx.clone());
            let app = GuiAppImpl::new(
                (cmd_tx, evt_rx), (ui_evt_tx.clone(), ui_evt_rx), token, ua, from_saved, ctx.clone(),
            );
            if let Some(listener) = single_instance_listener {
                spawn_single_instance_listener(listener, ui_evt_tx, ctx);
            }
            Ok(Box::new(app))
        }),
    )
}

fn spawn_single_instance_listener(listener: std::net::TcpListener, ui_evt_tx: Sender<UiEvent>, ctx: egui::Context) {
    std::thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let mut buf = [0u8; 64];
            let n = std::io::Read::read(&mut stream, &mut buf).unwrap_or(0);
            let msg = String::from_utf8_lossy(&buf[..n]);
            if msg.trim() == "show" {
                let _ = ui_evt_tx.send(UiEvent::ShowWindow);
                ctx.request_repaint();
            }
        }
    });
}

fn resolve_startup_credentials(
    env_token: Option<String>,
    env_ua: Option<String>,
) -> (Option<String>, Option<String>, bool) {
    let env_token = env_token.filter(|v| !v.trim().is_empty());
    let env_ua = env_ua.filter(|v| !v.trim().is_empty());
    if env_token.is_some() && env_ua.is_some() {
        return (env_token, env_ua, false);
    }
    let (saved_token, saved_ua) = storage::load_saved_credentials();
    if saved_token.is_some() && saved_ua.is_some() {
        return (saved_token, saved_ua, true);
    }
    (None, None, false)
}

#[derive(Clone, Copy, Debug)]
enum MediaHotkey {
    PlayPause,
    Stop,
    Next,
    Prev,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RepeatMode {
    Off,
    All,
    One,
}

impl RepeatMode {
    fn from_str(s: &str) -> Self {
        match s { "all" => Self::All, "one" => Self::One, _ => Self::Off }
    }
    fn as_str(self) -> &'static str {
        match self { Self::Off => "off", Self::All => "all", Self::One => "one" }
    }
    fn next(self) -> Self {
        match self { Self::Off => Self::All, Self::All => Self::One, Self::One => Self::Off }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum LoadSource {
    Tracks,
    Playlists,
    PlaylistTracks,
    Search,
    Recommendations,
    UserId,
}

/// Latest request id per source. Results and errors with an older id are stale and must be dropped.
#[derive(Default)]
struct RequestIds([u64; 6]);

impl RequestIds {
    fn begin(&mut self, source: LoadSource) -> u64 {
        let id = &mut self.0[source as usize];
        *id = id.wrapping_add(1);
        *id
    }

    fn is_current(&self, source: LoadSource, request_id: u64) -> bool {
        self.0[source as usize] == request_id
    }

    fn invalidate_all(&mut self) {
        for id in &mut self.0 {
            *id = id.wrapping_add(1);
        }
    }
}

enum UiEvent {
    TracksLoaded { request_id: u64, offset: usize, count: Option<u64>, items: Vec<Track> },
    PlaylistsLoaded { request_id: u64, offset: usize, count: Option<u64>, items: Vec<PlaylistView> },
    PlaylistTracksLoaded { request_id: u64, playlist_id: i64, owner_id: i64, offset: usize, count: Option<u64>, items: Vec<Track> },
    SearchLoaded { query: String, request_id: u64, offset: usize, count: Option<u64>, items: Vec<Track> },
    RecommendationsLoaded { request_id: u64, replace: bool, items: Vec<Track> },
    AddDone { track_id: TrackId },
    AddError { track_id: TrackId, msg: String, auth: bool },
    DeleteDone { track_id: TrackId },
    DeleteError { track_id: TrackId, msg: String, auth: bool },
    MediaKey(MediaHotkey),
    TrayClick(MouseButton, MouseButtonState),
    TrayMenu(String),
    ShowWindow,
    RestoredTrackResolved { track: Track },
    RestoredTrackUnavailable(String),
    RecentResolved { items: Vec<Track>, unavailable: Vec<TrackId>, network_failed: bool, halt: Option<String> },
    RecentClickResolved { tid: TrackId, result: Result<Track, String> },
    MyUserId { request_id: u64, id: i64 },
    LoadError { source: LoadSource, request_id: u64, msg: String, auth: bool },
    CoverLoaded { url: String, image: Option<egui::ColorImage>, dominant_color: Option<[u8; 3]> },
    UpdateAvailable(updater::UpdateInfo),
    UpdateCheckUpToDate,
    UpdateError(String),
    UpdateReadyToRestart,
}
struct GuiAppImpl {
    cmd_tx: Sender<PlayerCmd>,
    evt_rx: Receiver<PlayerEvent>,
    ui_evt_tx: Sender<UiEvent>,
    ui_evt_rx: Receiver<UiEvent>,
    token: String,
    ua: String,
    logged_in: bool,
    login_input: String,
    my_user_id: Option<i64>,
    my_user_id_pending: bool,
    my_user_id_failed: bool,

    tracks: Vec<Track>,
    tracks_count: Option<u64>,
    loading_tracks: bool,
    next_offset: usize,
    filter_autoload_stopped: bool,
    my_status: String,

    playlists: Vec<PlaylistView>,
    playlists_count: Option<u64>,
    loading_playlists: bool,
    playlists_offset: usize,
    playlists_status: String,
    selected_playlist: Option<usize>,
    playlist_tracks: Vec<Track>,
    playlist_tracks_count: Option<u64>,
    loading_playlist_tracks: bool,
    playlist_tracks_offset: usize,
    playlist_status: String,

    search_query: String,
    search_input: String,
    search_tracks: Vec<Track>,
    search_count: Option<u64>,
    loading_search: bool,
    search_offset: usize,
    search_status: String,
    requests: RequestIds,

    rec_tracks: Vec<Track>,
    rec_loaded_once: bool,
    rec_loading: bool,
    rec_status: String,
    rec_no_more: bool,
    rec_waiting_next: bool,
    rec_empty_retries: u8,
    recent_resolving: bool,
    recent_resolve_done: bool,
    recent_click_inflight: Option<TrackId>,
    recent_unavailable: HashSet<TrackId>,
    rec_target: Option<(TrackId, String)>,
    focus_field: bool,

    queue: Vec<Track>,
    queue_source: QueueSource,
    queue_playlist: Option<(i64, i64)>,
    queue_search_query: Option<String>,

    status: String,
    status_expires_at: Option<Instant>,
    update_info: Option<updater::UpdateInfo>,
    update_check_manual: bool,
    update_downloading: bool,
    update_failed: bool,
    now_playing: Option<NowPlaying>,
    volume: f32,
    volume_before_mute: Option<f32>,
    seek_drag: Option<u64>,
    pending_play_track_id: Option<TrackId>,
    selected_index: Option<usize>,
    active_tab: Tab,
    current_gen: u64,
    add_states: std::collections::HashMap<TrackId, AddState>,
    delete_states: std::collections::HashMap<TrackId, DeleteState>,
    fps_enabled: bool,
    tab_widths: Option<[f32; 5]>,
    fps_passes: u64,
    fps_frames: u64,
    fps_logic: u64,
    fps_last: Instant,
    last_frame: Instant,
    egui_ctx: egui::Context,
    using_saved_credentials: bool,
    credentials_saved: bool,
    _hotkey_manager: Option<GlobalHotKeyManager>,
    hotkey_status: String,
    restored_track: Option<Track>,
    restored_track_pending: bool,
    recent_tracks: Vec<Track>,
    _tray_icon: Option<TrayIcon>,
    tray_menu_show_id: String,
    tray_menu_playpause_id: String,
    tray_menu_next_id: String,
    tray_menu_quit_id: String,
    window_hidden: bool,
    quit_requested: bool,
    player_channel_closed: bool,
    last_tray_tooltip: String,
    my_filter: String,
    tracks_version: u64,
    my_filter_cache: Vec<usize>,
    my_filter_cache_key: (u64, String),
    scroll_to_track_idx: Option<usize>,
    pending_jump: Option<TrackId>,
    repeat_mode: RepeatMode,
    shuffle: bool,
    shuffle_played: HashSet<TrackId>,
    shuffle_history: Vec<TrackId>,
    shuffle_rng: Xorshift64,
    shuffle_queue_key_state: Option<ShuffleQueueKey>,
    cjk_font_loaded: bool,
    indic_font_loaded: bool,
    cover_cache: covers::CoverCache,
    cover_tx: Sender<(String, u32)>,
    cover_seq: u64,
}

fn make_tray_icon() -> anyhow::Result<TrayIconImage> {
    let rgba = include_bytes!("../assets/icon_256.rgba").to_vec();
    Ok(TrayIconImage::from_rgba(rgba, 256, 256)?)
}

impl GuiAppImpl {
    fn new(
        (cmd_tx, evt_rx): (Sender<PlayerCmd>, Receiver<PlayerEvent>),
        (ui_evt_tx, ui_evt_rx): (Sender<UiEvent>, Receiver<UiEvent>),
        token: Option<String>,
        ua: Option<String>,
        using_saved_credentials: bool,
        egui_ctx: egui::Context,
    ) -> Self {
        let logged_in = token.as_ref().map(|t| !t.is_empty()).unwrap_or(false)
            && ua.as_ref().map(|u| !u.is_empty()).unwrap_or(false);
        let ua_val = ua.unwrap_or_else(|| DEFAULT_ANDROID_UA.to_string());
        let volume = storage::load_volume().clamp(0.0, 1.0);
        let shuffle = storage::load_shuffle();
        let (cover_tx, cover_rx) = std::sync::mpsc::channel::<(String, u32)>();
        let cover_rx = Arc::new(Mutex::new(cover_rx));
        let cover_client = covers::build_client(&ua_val);
        for _ in 0..2 {
            let cover_rx = cover_rx.clone();
            let cover_events = ui_evt_tx.clone();
            let cover_ctx = egui_ctx.clone();
            let cover_client = cover_client.clone();
            std::thread::spawn(move || {
                let Some(client) = cover_client else { return; };
                loop {
                    let (url, max_dim) = match cover_rx.lock() {
                        Ok(guard) => match guard.recv() {
                            Ok(job) => job,
                            Err(_) => break,
                        },
                        Err(_) => break,
                    };
                    let result = covers::load_cover(&client, &url, max_dim);
                    match result {
                        Some((image, dominant_color)) => {
                            let _ = cover_events.send(UiEvent::CoverLoaded { url, image: Some(image), dominant_color });
                        }
                        None => {
                            let _ = cover_events.send(UiEvent::CoverLoaded { url, image: None, dominant_color: None });
                        }
                    }
                    cover_ctx.request_repaint();
                }
            });
        }
        let mut app = Self {
            cmd_tx,
            evt_rx,
            ui_evt_tx,
            ui_evt_rx,
            token: token.unwrap_or_default(),
            ua: ua_val,
            logged_in,
            login_input: String::new(),
            my_user_id: None,
            my_user_id_pending: false,
            my_user_id_failed: false,

            tracks: Vec::new(),
            tracks_count: None,
            loading_tracks: false,
            next_offset: 0,
            filter_autoload_stopped: false,
            my_status: String::new(),

            playlists: Vec::new(),
            playlists_count: None,
            loading_playlists: false,
            playlists_offset: 0,
            playlists_status: String::new(),
            selected_playlist: None,
            playlist_tracks: Vec::new(),
            playlist_tracks_count: None,
            loading_playlist_tracks: false,
            playlist_tracks_offset: 0,
            playlist_status: String::new(),

            search_query: String::new(),
            search_input: String::new(),
            search_tracks: Vec::new(),
            search_count: None,
            loading_search: false,
            search_offset: 0,
            search_status: String::new(),
            requests: RequestIds::default(),

            rec_tracks: Vec::new(),
            rec_loaded_once: false,
            rec_loading: false,
            rec_status: String::new(),
            rec_no_more: false,
            rec_waiting_next: false,
            rec_empty_retries: 0,
            recent_resolving: false,
            recent_resolve_done: false,
            recent_click_inflight: None,
            recent_unavailable: HashSet::new(),
            rec_target: None,
            focus_field: false,

            queue: Vec::new(),
            queue_source: QueueSource::MyMusic,
            queue_playlist: None,
            queue_search_query: None,

            status: if logged_in { String::new() } else { LOGIN_REQUIRED_TEXT.to_string() },
            status_expires_at: None,
            update_info: None,
            update_check_manual: false,
            update_downloading: false,
            update_failed: false,
            now_playing: None,
            volume,
            volume_before_mute: None,
            seek_drag: None,
            pending_play_track_id: None,
            selected_index: None,
            active_tab: Tab::MyMusic,
            current_gen: 0,
            add_states: std::collections::HashMap::new(),
            delete_states: std::collections::HashMap::new(),
            fps_enabled: std::env::var_os("VKMUSIC_FPS").as_deref() == Some(std::ffi::OsStr::new("1")),
            tab_widths: None,
            fps_passes: 0,
            fps_frames: 0,
            fps_logic: 0,
            fps_last: Instant::now(),
            last_frame: Instant::now(),
            egui_ctx: egui_ctx.clone(),
            using_saved_credentials,
            credentials_saved: false,
            _hotkey_manager: None,
            hotkey_status: String::new(),
            restored_track: storage::load_last_track().map(|t| Track {
                artist: t.artist,
                title: t.title,
                duration_secs: t.duration,
                url: None,
                owner_id: t.owner_id,
                id: t.audio_id,
                access_key: t.access_key,
                fallback_url: None,
                cover_small: None,
                cover_medium: None,
            }),
            restored_track_pending: false,
            recent_tracks: storage::saved_tracks_to_tracks(&storage::load_recent()),
            _tray_icon: None,
            tray_menu_show_id: String::new(),
            tray_menu_playpause_id: String::new(),
            tray_menu_next_id: String::new(),
            tray_menu_quit_id: String::new(),
            window_hidden: false,
            quit_requested: false,
            player_channel_closed: false,
            last_tray_tooltip: String::new(),
            my_filter: String::new(),
            tracks_version: 0,
            my_filter_cache: Vec::new(),
            my_filter_cache_key: (u64::MAX, String::new()),
            scroll_to_track_idx: None,
            pending_jump: None,
            repeat_mode: RepeatMode::from_str(&storage::load_repeat()),
            shuffle,
            shuffle_played: HashSet::new(),
            shuffle_history: Vec::new(),
            shuffle_rng: Xorshift64::from_time(),
            shuffle_queue_key_state: None,
            cjk_font_loaded: false,
            indic_font_loaded: false,
            cover_cache: covers::CoverCache::new(90),
            cover_tx,
            cover_seq: 0,
        };
        let _ = app.cmd_tx.send(PlayerCmd::SetVolume(app.volume));
        app.register_media_hotkeys();
        app.build_tray();
        #[cfg(not(test))]
        app.spawn_update_check(false);
        if app.logged_in {
            app.load_cached_lists();
            app.request_tracks_load();
        }
        app
    }
    fn load_cached_lists(&mut self) {
        let Some(cache) = storage::load_cache() else { return; };
        if let Some(arr) = cache.get("tracks").and_then(|v| v.as_array()) {
            let tracks: Vec<Track> = arr.iter().map(Track::from_value).collect();
            if !tracks.is_empty() {
                self.tracks = tracks;
                self.tracks_version += 1;
            }
        }
        if let Some(c) = cache.get("tracks_count").and_then(|v| v.as_u64()) {
            self.tracks_count = Some(c);
        }
        if let Some(arr) = cache.get("playlists").and_then(|v| v.as_array()) {
            let playlists: Vec<PlaylistView> = arr.iter().filter_map(|v| api::Playlist::from_value(v).map(PlaylistView::from_api)).collect();
            if !playlists.is_empty() {
                self.playlists = playlists;
            }
        }
        if let Some(c) = cache.get("playlists_count").and_then(|v| v.as_u64()) {
            self.playlists_count = Some(c);
        }
    }
    fn persist_tracks_cache(&self) {
        let tracks: Vec<serde_json::Value> = self.tracks.iter().take(100).map(|t| serde_json::json!({
            "owner_id": t.owner_id, "id": t.id, "access_key": t.access_key,
            "artist": t.artist, "title": t.title, "duration": t.duration_secs,
            "cover_small": t.cover_small, "cover_medium": t.cover_medium,
        })).collect();
        let tracks_count = self.tracks_count;
        storage::update_cache(move |cache| {
            cache["tracks"] = serde_json::Value::Array(tracks);
            cache["tracks_count"] = serde_json::json!(tracks_count);
        });
    }
    fn persist_playlists_cache(&self) {
        let playlists: Vec<serde_json::Value> = self.playlists.iter().take(100).map(|p| serde_json::json!({
            "owner_id": p.owner_id, "id": p.id, "access_key": p.access_key,
            "title": p.title, "count": p.count,
            "cover_small": p.cover_small, "cover_medium": p.cover_medium,
        })).collect();
        let playlists_count = self.playlists_count;
        storage::update_cache(move |cache| {
            cache["playlists"] = serde_json::Value::Array(playlists);
            cache["playlists_count"] = serde_json::json!(playlists_count);
        });
    }
    fn persist_window_geometry(&self, ctx: &egui::Context) {
        let geo = ctx.input(|i| {
            let v = i.viewport();
            if v.minimized.unwrap_or(false) { return None; }
            let o = v.outer_rect?;
            let inn = v.inner_rect?;
            Some((o.min.x, o.min.y, inn.width(), inn.height()))
        });
        if let Some((x, y, w, h)) = geo {
            storage::save_window_geometry(x, y, w, h);
        }
    }
    fn request_tracks_load(&mut self) {
        if self.loading_tracks || status_is_error(&self.my_status) { return; }
        let need_more = match self.tracks_count {
            Some(c) => (self.next_offset as u64) < c,
            None => true,
        };
        if !need_more { return; }
        self.loading_tracks = true;
        self.my_status.clear();
        let token = self.token.clone();
        let ua = self.ua.clone();
        let request_id = self.requests.begin(LoadSource::Tracks);
        let offset = self.next_offset;
        let tx = self.ui_evt_tx.clone();
        let ctx = self.egui_ctx.clone();
        std::thread::spawn(move || {
            let res = (|| -> anyhow::Result<(Option<u64>, Vec<Track>)> {
                let client = api::build_client(&ua)?;
                let offset_s = offset.to_string();
                let resp: AudioGetResponse = api::vk_call(
                    &client,
                    &token,
                    "audio.get",
                    &[("count", "100"), ("offset", offset_s.as_str())],
                )?;
                let items = resp.items.unwrap_or_default();
                let tracks = items.iter().map(Track::from_value).collect::<Vec<_>>();
                Ok((resp.count, tracks))
            })();
            match res {
                Ok((count, items)) => { let _ = tx.send(UiEvent::TracksLoaded { request_id, offset, count, items }); }
                Err(e) => {
                    let auth = api::is_auth_error(&e);
                    let msg = api::sanitize_output(&format!("{e:#}"));
                    let _ = tx.send(UiEvent::LoadError { source: LoadSource::Tracks, request_id, msg, auth });
                }
            }
            ctx.request_repaint();
        });
    }

    fn request_playlists_load(&mut self) {
        if self.loading_playlists || status_is_error(&self.playlists_status) { return; }
        let need_more = match self.playlists_count {
            Some(c) => (self.playlists_offset as u64) < c,
            None => true,
        };
        if !need_more { return; }
        self.loading_playlists = true;
        self.playlists_status.clear();
        let token = self.token.clone();
        let ua = self.ua.clone();
        let request_id = self.requests.begin(LoadSource::Playlists);
        let offset = self.playlists_offset;
        let tx = self.ui_evt_tx.clone();
        let ctx = self.egui_ctx.clone();
        std::thread::spawn(move || {
            let res = (|| -> anyhow::Result<(Option<u64>, Vec<PlaylistView>)> {
                let client = api::build_client(&ua)?;
                let users: Vec<serde_json::Value> = api::vk_call(&client, &token, "users.get", &[])?;
                let user = users.first().ok_or_else(|| anyhow::anyhow!("users.get returned no user"))?;
                let user_id = user.get("id").and_then(serde_json::Value::as_i64).ok_or_else(|| anyhow::anyhow!("users.get missing id"))?;
                let owner_s = user_id.to_string();
                let offset_s = offset.to_string();
                let resp: api::PlaylistsGetResponse = api::vk_call(
                    &client,
                    &token,
                    "audio.getPlaylists",
                    &[("owner_id", owner_s.as_str()), ("count", "100"), ("offset", offset_s.as_str())],
                )?;
                let items = resp.items.unwrap_or_default();
                let playlists = items.iter().filter_map(api::Playlist::from_value).map(PlaylistView::from_api).collect::<Vec<_>>();
                Ok((resp.count, playlists))
            })();
            match res {
                Ok((count, items)) => { let _ = tx.send(UiEvent::PlaylistsLoaded { request_id, offset, count, items }); }
                Err(e) => {
                    let auth = api::is_auth_error(&e);
                    let msg = api::sanitize_output(&format!("{e:#}"));
                    let _ = tx.send(UiEvent::LoadError { source: LoadSource::Playlists, request_id, msg, auth });
                }
            }
            ctx.request_repaint();
        });
    }

    fn open_playlist(&mut self, index: usize) {
        if index >= self.playlists.len() { return; }
        self.selected_playlist = Some(index);
        self.playlist_tracks.clear();
        self.playlist_tracks_count = None;
        self.loading_playlist_tracks = false;
        self.playlist_tracks_offset = 0;
        self.playlist_status.clear();
        self.request_playlist_tracks_load();
    }

    fn request_playlist_tracks_load(&mut self) {
        let Some(pidx) = self.selected_playlist else { return; };
        let Some(pl) = self.playlists.get(pidx).cloned() else { return; };
        if self.loading_playlist_tracks || status_is_error(&self.playlist_status) { return; }
        let need_more = match self.playlist_tracks_count {
            Some(c) => (self.playlist_tracks_offset as u64) < c,
            None => true,
        };
        if !need_more { return; }
        self.loading_playlist_tracks = true;
        self.playlist_status.clear();
        let token = self.token.clone();
        let ua = self.ua.clone();
        let request_id = self.requests.begin(LoadSource::PlaylistTracks);
        let offset = self.playlist_tracks_offset;
        let tx = self.ui_evt_tx.clone();
        let ctx = self.egui_ctx.clone();
        std::thread::spawn(move || {
            let res = (|| -> anyhow::Result<(Option<u64>, Vec<Track>)> {
                let client = api::build_client(&ua)?;
                let owner_s = pl.owner_id.to_string();
                let album_s = pl.id.to_string();
                let offset_s = offset.to_string();
                let mut params: Vec<(&str, &str)> = vec![
                    ("owner_id", owner_s.as_str()),
                    ("album_id", album_s.as_str()),
                    ("count", "100"),
                    ("offset", offset_s.as_str()),
                ];
                if let Some(ak) = pl.access_key.as_deref() {
                    params.push(("access_key", ak));
                }
                let resp: AudioGetResponse = api::vk_call(&client, &token, "audio.get", &params)?;
                let items = resp.items.unwrap_or_default();
                let tracks = items.iter().map(Track::from_value).collect::<Vec<_>>();
                Ok((resp.count, tracks))
            })();
            match res {
                Ok((count, items)) => { let _ = tx.send(UiEvent::PlaylistTracksLoaded { request_id, playlist_id: pl.id, owner_id: pl.owner_id, offset, count, items }); }
                Err(e) => {
                    let auth = api::is_auth_error(&e);
                    let msg = api::sanitize_output(&format!("{e:#}"));
                    let _ = tx.send(UiEvent::LoadError { source: LoadSource::PlaylistTracks, request_id, msg, auth });
                }
            }
            ctx.request_repaint();
        });
    }

    fn start_search(&mut self) {
        let q = self.search_input.trim().to_string();
        self.search_query = q.clone();
        self.search_tracks.clear();
        self.search_count = None;
        self.search_offset = 0;
        self.loading_search = false;
        self.search_status.clear();
        self.requests.begin(LoadSource::Search);
        if q.is_empty() {
            self.search_status = EMPTY_SEARCH_IDLE_SUB.to_string();
            return;
        }
        self.request_search_load();
    }

    fn request_search_load(&mut self) {
        if self.search_query.trim().is_empty() { return; }
        if self.loading_search || status_is_error(&self.search_status) { return; }
        let need_more = match self.search_count {
            Some(c) => (self.search_offset as u64) < c,
            None => true,
        };
        if !need_more { return; }
        self.loading_search = true;
        self.search_status.clear();
        let token = self.token.clone();
        let ua = self.ua.clone();
        let offset = self.search_offset;
        let query = self.search_query.clone();
        let request_id = self.requests.begin(LoadSource::Search);
        let tx = self.ui_evt_tx.clone();
        let ctx = self.egui_ctx.clone();
        std::thread::spawn(move || {
            let res = (|| -> anyhow::Result<(Option<u64>, Vec<Track>)> {
                let client = api::build_client(&ua)?;
                let offset_s = offset.to_string();
                let resp: AudioGetResponse = api::vk_call(
                    &client,
                    &token,
                    "audio.search",
                    &[("q", query.as_str()), ("count", "50"), ("offset", offset_s.as_str())],
                )?;
                let items = resp.items.unwrap_or_default();
                let tracks = items.iter().map(Track::from_value).collect::<Vec<_>>();
                Ok((resp.count, tracks))
            })();
            match res {
                Ok((count, items)) => { let _ = tx.send(UiEvent::SearchLoaded { query, request_id, offset, count, items }); }
                Err(e) => {
                    let auth = api::is_auth_error(&e);
                    let msg = api::sanitize_output(&format!("{e:#}"));
                    let _ = tx.send(UiEvent::LoadError { source: LoadSource::Search, request_id, msg, auth });
                }
            }
            ctx.request_repaint();
        });
    }

        fn request_recommendations(&mut self, replace: bool) {
        if self.rec_loading { return; }
        if !replace && self.rec_no_more { return; }
        self.rec_loading = true;
        self.rec_status.clear();
        if replace {
            self.rec_no_more = false;
        }
        let request_id = self.requests.begin(LoadSource::Recommendations);
        let target = self.rec_target.as_ref().map(|(t, _)| format!("{}_{}", t.owner_id, t.id));
        let token = self.token.clone();
        let ua = self.ua.clone();
        let tx = self.ui_evt_tx.clone();
        let ctx = self.egui_ctx.clone();
        std::thread::spawn(move || {
            let res = (|| -> anyhow::Result<Vec<Track>> {
                let client = api::build_client(&ua)?;
                let mut params: Vec<(&str, &str)> = vec![("count", "50")];
                if let Some(target) = target.as_deref() {
                    params.push(("target_audio", target));
                }
                let resp: AudioGetResponse = api::vk_call(&client, &token, "audio.getRecommendations", &params)?;
                let items = resp.items.unwrap_or_default();
                Ok(items.iter().map(Track::from_value).collect::<Vec<_>>())
            })();
            match res {
                Ok(items) => { let _ = tx.send(UiEvent::RecommendationsLoaded { request_id, replace, items }); }
                Err(e) => {
                    let auth = api::is_auth_error(&e);
                    let msg = api::sanitize_output(&format!("{e:#}"));
                    let _ = tx.send(UiEvent::LoadError { source: LoadSource::Recommendations, request_id, msg, auth });
                }
            }
            ctx.request_repaint();
        });
    }

    fn open_similar_tracks(&mut self, target: TrackId, caption: String) {
        self.rec_target = Some((target, caption));
        self.active_tab = Tab::Recommendations;
        self.rec_tracks.clear();
        self.rec_loaded_once = false;
        self.rec_loading = false;
        self.rec_no_more = false;
        self.rec_waiting_next = false;
        self.rec_empty_retries = 0;
        self.rec_status.clear();
        self.request_recommendations(true);
    }

    fn request_generic_recommendations(&mut self) {
        if self.rec_target.take().is_some() {
            self.rec_tracks.clear();
            self.rec_loading = false;
            self.rec_waiting_next = false;
            self.rec_empty_retries = 0;
        }
        self.request_recommendations(true);
    }

    fn save_current_track(&mut self) {
        let Some(np) = self.now_playing.as_ref() else {
            self.status = SAVE_NO_TRACK_TEXT.to_string();
            self.status_expires_at = None;
            return;
        };
        let Some(dir) = save_directory() else {
            self.status = SAVE_NO_DIR_TEXT.to_string();
            self.status_expires_at = None;
            return;
        };
        let stem = sanitize_file_name(&format!("{} - {}", np.artist, np.title));
        let path = unique_save_path(&dir, &stem);
        if self.cmd_tx.send(PlayerCmd::SaveCurrent { path: path.clone() }).is_err() {
            self.status = SAVE_NO_TRACK_TEXT.to_string();
            self.status_expires_at = None;
            return;
        }
        self.status = format!("{SAVE_SAVING_PREFIX}{}", path.display());
        self.status_expires_at = None;
    }

    fn retry_recommendations_after_empty(&mut self) {
        self.rec_empty_retries = self.rec_empty_retries.saturating_add(1);
        if self.rec_empty_retries >= 3 {
            self.status = REC_NO_SUITABLE_TRACKS_TEXT.to_string();
            self.status_expires_at = None;
            self.rec_status = REC_NO_SUITABLE_TRACKS_TEXT.to_string();
            self.now_playing = None;
            self.sync_tray_tooltip(theme::APP_NAME);
            return;
        }
        self.rec_waiting_next = true;
        self.request_recommendations(false);
    }

    fn logout_to_login(&mut self, message: Option<String>) {
        storage::delete_credentials();
        self.token.clear();
        self.login_input.clear();
        self.logged_in = false;
        self.using_saved_credentials = false;
        self.credentials_saved = false;
        self.my_user_id = None;
        self.my_user_id_pending = false;
        self.my_user_id_failed = false;
        self.requests.invalidate_all();

        self.tracks.clear(); self.tracks_version += 1; self.tracks_count = None; self.loading_tracks = false; self.next_offset = 0; self.my_status.clear();
        self.playlists.clear(); self.playlists_count = None; self.loading_playlists = false; self.playlists_offset = 0; self.playlists_status.clear();
        self.selected_playlist = None; self.playlist_tracks.clear(); self.playlist_tracks_count = None; self.loading_playlist_tracks = false; self.playlist_tracks_offset = 0; self.playlist_status.clear();
        self.search_query.clear(); self.search_input.clear(); self.search_tracks.clear(); self.search_count = None; self.loading_search = false; self.search_offset = 0; self.search_status.clear();
        self.rec_tracks.clear(); self.rec_loaded_once = false; self.rec_loading = false; self.rec_status.clear(); self.rec_no_more = false; self.rec_waiting_next = false; self.rec_empty_retries = 0; self.rec_target = None;

        self.queue.clear(); self.queue_source = QueueSource::MyMusic; self.queue_playlist = None; self.queue_search_query = None;
        self.clear_shuffle_round();
        self.shuffle_queue_key_state = None;
        self.add_states.clear();
        self.delete_states.clear();

        self.now_playing = None;
        self.restored_track = None;
        self.restored_track_pending = false;
        self.recent_click_inflight = None;
        self.pending_play_track_id = None;
        self.selected_index = None;
        self.seek_drag = None;
        self.current_gen = 0;
        self.active_tab = Tab::MyMusic;
        let _ = self.cmd_tx.send(PlayerCmd::Stop);
        self.status = message.unwrap_or_else(|| LOGIN_REQUIRED_TEXT.to_string());
        self.status_expires_at = None;
    }
fn set_queue_for_my_music(&mut self) {
        self.queue = self.tracks.clone();
        self.queue_source = QueueSource::MyMusic;
        self.queue_playlist = None;
        self.queue_search_query = None;
    }

    fn set_queue_for_playlist(&mut self) {
        let Some(pidx) = self.selected_playlist else { return; };
        let Some(pl) = self.playlists.get(pidx) else { return; };
        self.queue = self.playlist_tracks.clone();
        self.queue_source = QueueSource::Playlist;
        self.queue_playlist = Some((pl.owner_id, pl.id));
        self.queue_search_query = None;
    }

    fn set_queue_for_search(&mut self) {
        self.queue = self.search_tracks.clone();
        self.queue_source = QueueSource::Search;
        self.queue_playlist = None;
        self.queue_search_query = Some(self.search_query.clone());
    }

    fn set_queue_for_recommendations(&mut self) {
        self.queue = self.rec_tracks.clone();
        self.queue_source = QueueSource::Recommendations;
        self.queue_playlist = None;
        self.queue_search_query = None;
    }

    fn request_recent_resolve(&mut self) {
        if self.recent_resolve_done || self.recent_resolving || !self.logged_in || self.token.trim().is_empty() { return; }
        let pending: Vec<(i64, i64)> = self.recent_tracks.iter().filter(|t| t.url.is_none() && !self.recent_unavailable.contains(&TrackId::from_track(t))).map(|t| (t.owner_id, t.id)).collect();
        if pending.is_empty() {
            self.recent_resolve_done = true;
            return;
        }
        self.recent_resolving = true;
        let token = self.token.clone();
        let ua = self.ua.clone();
        let tx = self.ui_evt_tx.clone();
        let ctx = self.egui_ctx.clone();
        std::thread::spawn(move || {
            let mut items: Vec<Track> = Vec::new();
            let mut unavailable: Vec<TrackId> = Vec::new();
            let mut network_failed = false;
            let mut halt: Option<String> = None;
            let client = match api::build_client(&ua) {
                Ok(c) => Some(c),
                Err(_) => { halt = Some(RECENT_RESOLVE_HALT_TEXT.to_string()); None }
            };
            if let Some(client) = client {
                for (i, (owner_id, id)) in pending.iter().enumerate() {
                    if i > 0 { std::thread::sleep(Duration::from_millis(350)); }
                    let audios = format!("{}_{}", owner_id, id);
                    let res: anyhow::Result<Vec<serde_json::Value>> = api::vk_call(&client, &token, "audio.getById", &[("audios", audios.as_str())]);
                    match res {
                        Ok(v) => match v.first().map(Track::from_value) {
                            Some(t) if t.is_playable() => items.push(t),
                            _ => unavailable.push(TrackId { owner_id: *owner_id, id: *id }),
                        },
                        Err(e) => {
                            if is_recent_halt_error(&e) {
                                halt = Some(RECENT_RESOLVE_HALT_TEXT.to_string());
                                break;
                            }
                            network_failed = true;
                        }
                    }
                }
            }
            let _ = tx.send(UiEvent::RecentResolved { items, unavailable, network_failed, halt });
            ctx.request_repaint();
        });
    }

    fn request_recent_click_resolve(&mut self, tid: TrackId) {
        if self.recent_click_inflight == Some(tid) { return; }
        if !self.logged_in || self.token.trim().is_empty() { return; }
        self.recent_click_inflight = Some(tid);
        self.restored_track_pending = false;
        self.status = RECENT_LOADING_TEXT.to_string();
        self.status_expires_at = None;
        let token = self.token.clone();
        let ua = self.ua.clone();
        let tx = self.ui_evt_tx.clone();
        let ctx = self.egui_ctx.clone();
        let audios = format!("{}_{}", tid.owner_id, tid.id);
        std::thread::spawn(move || {
            let res = (|| -> anyhow::Result<Track> {
                let client = api::build_client(&ua)?;
                let items: Vec<serde_json::Value> = api::vk_call(&client, &token, "audio.getById", &[("audios", audios.as_str())])?;
                let item = items.into_iter().next().ok_or_else(|| anyhow::anyhow!("track unavailable"))?;
                Ok(Track::from_value(&item))
            })();
            let result = res.map_err(|_| SAVED_TRACK_UNAVAILABLE_TEXT.to_string());
            let _ = tx.send(UiEvent::RecentClickResolved { tid, result });
            ctx.request_repaint();
        });
    }

    fn set_queue_for_recent(&mut self) {
        self.queue = self.recent_tracks.clone();
        self.queue_source = QueueSource::Recent;
        self.queue_playlist = None;
        self.queue_search_query = None;
    }

    fn set_now_playing_loading(&mut self, artist: &str, title: &str, duration_secs: Option<u64>, tid: TrackId) {
        self.now_playing = Some(NowPlaying {
            artist: artist.to_string(),
            title: title.to_string(),
            base_secs: 0.0,
            started_at: None,
            duration_secs,
            paused: true,
            track_id: Some(tid),
        });
        self.seek_drag = None;
    }

    fn spawn_update_check(&mut self, manual: bool) {
        self.update_check_manual = manual;
        self.update_failed = false;
        if manual {
            self.status = UPDATE_CHECKING_TEXT.to_string();
            self.status_expires_at = None;
        }
        let tx = self.ui_evt_tx.clone();
        let ctx = self.egui_ctx.clone();
        std::thread::spawn(move || {
            match updater::check_latest_release(env!("CARGO_PKG_VERSION")) {
                Ok(Some(info)) => { let _ = tx.send(UiEvent::UpdateAvailable(info)); }
                Ok(None) => { let _ = tx.send(UiEvent::UpdateCheckUpToDate); }
                Err(msg) => { let _ = tx.send(UiEvent::UpdateError(msg)); }
            }
            ctx.request_repaint();
        });
    }

    fn start_update_download(&mut self) {
        let Some(info) = self.update_info.clone() else { return; };
        if self.update_downloading { return; }
        self.update_downloading = true;
        self.update_failed = false;
        self.update_check_manual = true;
        self.status = UPDATE_DOWNLOADING_TEXT.to_string();
        self.status_expires_at = None;
        let tx = self.ui_evt_tx.clone();
        let ctx = self.egui_ctx.clone();
        std::thread::spawn(move || {
            match updater::download_and_launch_update(&info) {
                Ok(()) => { let _ = tx.send(UiEvent::UpdateReadyToRestart); }
                Err(msg) => { let _ = tx.send(UiEvent::UpdateError(msg)); }
            }
            ctx.request_repaint();
        });
    }

    fn play_from_list(&mut self, source: QueueSource, index: usize) {
        let Some(track) = self.list_track(source, index).cloned() else { return; };
        if !track.is_playable() {
            if source == QueueSource::Recent { self.request_recent_click_resolve(TrackId::from_track(&track)); }
            return;
        }
        match source {
            QueueSource::MyMusic => {
                if self.my_filter.trim().is_empty() {
                    self.set_queue_for_my_music();
                } else {
                    self.refresh_my_filter_cache();
                    let filtered: Vec<Track> = self.my_filter_cache.iter().filter_map(|&i| self.tracks.get(i).cloned()).collect();
                    self.queue = filtered;
                    self.queue_source = QueueSource::MyMusic;
                    self.queue_playlist = None;
                    self.queue_search_query = None;
                }
            }
            QueueSource::Playlist => self.set_queue_for_playlist(),
            QueueSource::Search => self.set_queue_for_search(),
            QueueSource::Recommendations => self.set_queue_for_recommendations(),
            QueueSource::Recent => self.set_queue_for_recent(),
        }
        self.cancel_pending_resolves();
        self.selected_index = Some(index);
        self.rec_empty_retries = 0;
        let tid = TrackId::from_track(&track);
        self.sync_shuffle_queue();
        self.mark_shuffle_played(tid);
        self.pending_play_track_id = Some(tid);
        self.set_now_playing_loading(&track.artist, &track.title, track.duration_secs, tid);
        let _ = self.cmd_tx.send(PlayerCmd::PlayTrack { track });
    }

    fn cancel_pending_resolves(&mut self) {
        let restore = std::mem::take(&mut self.restored_track_pending);
        let recent = self.recent_click_inflight.take().is_some();
        if restore || recent { self.clear_status(); }
    }

    fn play_track_id(&mut self, track_id: TrackId) {
        let Some(pos) = self.queue.iter().position(|t| TrackId::from_track(t) == track_id) else { return; };
        let track = self.queue[pos].clone();
        if !track.is_playable() { return; }
        self.cancel_pending_resolves();
        self.rec_empty_retries = 0;
        self.pending_play_track_id = Some(track_id);
        self.set_now_playing_loading(&track.artist, &track.title, track.duration_secs, track_id);
        let _ = self.cmd_tx.send(PlayerCmd::PlayTrack { track });
    }

    fn find_next_playable_id(&self, from: TrackId, dir: i32) -> Option<TrackId> {
        if self.queue.is_empty() { return None; }
        let pos = self.queue.iter().position(|t| TrackId::from_track(t) == from)?;
        let mut i = pos as i32 + dir;
        while i >= 0 && (i as usize) < self.queue.len() {
            let idx = i as usize;
            if self.queue[idx].is_playable() {
                return Some(TrackId::from_track(&self.queue[idx]));
            }
            i += dir;
        }
        None
    }

    fn first_playable_in_queue(&self) -> Option<TrackId> {
        self.queue.iter().find(|t| t.is_playable()).map(TrackId::from_track)
    }

    fn shuffle_queue_key(&self) -> ShuffleQueueKey {
        ShuffleQueueKey {
            source: self.queue_source,
            playlist: self.queue_playlist,
            search_query: self.queue_search_query.clone(),
            filter: if self.queue_source == QueueSource::MyMusic { self.my_filter.clone() } else { String::new() },
        }
    }

    fn clear_shuffle_round(&mut self) {
        self.shuffle_played.clear();
        self.shuffle_history.clear();
    }

    fn sync_shuffle_queue(&mut self) {
        let key = self.shuffle_queue_key();
        if self.shuffle_queue_key_state.as_ref() != Some(&key) {
            self.clear_shuffle_round();
            self.shuffle_queue_key_state = Some(key);
        }
    }

    fn shuffle_candidates(&self) -> Vec<TrackId> {
        self.queue.iter().filter(|t| t.is_playable()).map(TrackId::from_track).collect()
    }

    fn mark_shuffle_played(&mut self, tid: TrackId) {
        if !self.shuffle { return; }
        self.shuffle_played.insert(tid);
        if self.shuffle_history.last() != Some(&tid) {
            self.shuffle_history.push(tid);
            if self.shuffle_history.len() > 100 { self.shuffle_history.remove(0); }
        }
    }

    fn shuffle_next_id(&mut self, cur: TrackId) -> Option<TrackId> {
        let candidates = self.shuffle_candidates();
        pick_shuffle_id(&candidates, &self.shuffle_played, &mut self.shuffle_rng, Some(cur))
    }

    fn shuffle_repeat_id(&mut self, cur: TrackId) -> Option<TrackId> {
        let candidates = self.shuffle_candidates();
        if let Some(next) = pick_shuffle_id(&candidates, &self.shuffle_played, &mut self.shuffle_rng, Some(cur)) {
            return Some(next);
        }
        if candidates.contains(&cur) { Some(cur) } else { None }
    }

    fn shuffle_prev_id(&self, cur: TrackId) -> Option<TrackId> {
        if self.shuffle_history.is_empty() { return None; }
        let Some(pos) = self.shuffle_history.iter().rposition(|&tid| tid == cur) else {
            return self.shuffle_history.last().copied();
        };
        if pos == 0 { return None; }
        let candidates: HashSet<TrackId> = self.shuffle_candidates().into_iter().collect();
        self.shuffle_history[..pos].iter().rev().find(|&&tid| candidates.contains(&tid)).copied()
    }

    fn start_shuffle_track(&mut self, tid: TrackId) {
        self.mark_shuffle_played(tid);
        self.play_track_id(tid);
    }

    fn toggle_shuffle(&mut self) {
        self.shuffle = !self.shuffle;
        storage::save_shuffle(self.shuffle);
        self.clear_shuffle_round();
        self.sync_shuffle_queue();
        if self.shuffle
            && let Some(tid) = self.now_playing.as_ref().and_then(|np| np.track_id) {
                self.mark_shuffle_played(tid);
            }
    }

    fn play_next(&mut self) {
        self.advance_next(false);
    }

    fn play_next_autoplay(&mut self) {
        self.advance_next(true);
    }

    fn peek_next_track(&self) -> Option<Track> {
        let cur = self.now_playing.as_ref().and_then(|np| np.track_id)?;
        let tid = if self.repeat_mode == RepeatMode::One {
            if self.queue.iter().any(|t| TrackId::from_track(t) == cur && t.is_playable()) { Some(cur) } else { None }
        } else if self.shuffle {
            let candidates = self.shuffle_candidates();
            let mut rng = self.shuffle_rng;
            match pick_shuffle_id(&candidates, &self.shuffle_played, &mut rng, Some(cur)) {
                Some(n) => Some(n),
                None => {
                    if self.repeat_mode == RepeatMode::All {
                        let empty: HashSet<TrackId> = HashSet::new();
                        let mut rng2 = self.shuffle_rng;
                        pick_shuffle_id(&candidates, &empty, &mut rng2, Some(cur))
                            .or_else(|| if candidates.contains(&cur) { Some(cur) } else { None })
                    } else {
                        None
                    }
                }
            }
        } else {
            match self.find_next_playable_id(cur, 1) {
                Some(n) => Some(n),
                None => {
                    if self.queue_source == QueueSource::Recommendations && !self.rec_no_more {
                        None
                    } else if self.repeat_mode == RepeatMode::All {
                        self.first_playable_in_queue()
                    } else {
                        None
                    }
                }
            }
        };
        let tid = tid?;
        self.queue.iter().find(|t| TrackId::from_track(t) == tid).cloned()
    }

    fn preload_next(&mut self) {
        if let Some(track) = self.peek_next_track() {
            let _ = self.cmd_tx.send(PlayerCmd::Preload { track });
        }
    }

    fn advance_next(&mut self, autoplay: bool) {
        let Some(cur) = self.now_playing.as_ref().and_then(|np| np.track_id) else { return; };
        if autoplay && self.repeat_mode == RepeatMode::One {
            if self.queue.iter().any(|t| TrackId::from_track(t) == cur && t.is_playable()) {
                self.play_track_id(cur);
            } else {
                self.now_playing = None;
                self.sync_tray_tooltip(theme::APP_NAME);
            }
            return;
        }
        self.sync_shuffle_queue();
        if self.shuffle {
            if let Some(next) = self.shuffle_next_id(cur) {
                self.start_shuffle_track(next);
                return;
            }
        } else if let Some(next) = self.find_next_playable_id(cur, 1) {
            self.play_track_id(next);
            return;
        }
        if self.shuffle {
            if self.repeat_mode == RepeatMode::All {
                self.shuffle_played.clear();
                if let Some(next) = self.shuffle_repeat_id(cur) {
                    self.start_shuffle_track(next);
                    return;
                }
            } else if self.queue_source == QueueSource::Recommendations && !self.rec_no_more {
                self.rec_waiting_next = true;
                self.request_recommendations(false);
                return;
            }
        } else {
            if self.queue_source == QueueSource::Recommendations && !self.rec_no_more {
                self.rec_waiting_next = true;
                self.request_recommendations(false);
                return;
            }
            if self.repeat_mode == RepeatMode::All
                && let Some(first) = self.first_playable_in_queue() {
                    self.play_track_id(first);
                    return;
                }
        }
        self.now_playing = None;
        if autoplay { self.sync_tray_tooltip(theme::APP_NAME); }
    }

    fn play_prev(&mut self) {
        let Some(cur) = self.now_playing.as_ref().and_then(|np| np.track_id) else { return; };
        if self.shuffle {
            self.sync_shuffle_queue();
            if let Some(prev) = self.shuffle_prev_id(cur) {
                self.play_track_id(prev);
                return;
            }
        }
        if let Some(prev) = self.find_next_playable_id(cur, -1) {
            self.play_track_id(prev);
        }
    }

    fn selected_or_playing_for_current_list(&self) -> Option<(QueueSource, usize)> {
        match self.active_tab {
            Tab::MyMusic => {
                let idx = self.selected_index.or_else(|| {
                    if self.queue_source == QueueSource::MyMusic {
                        self.now_playing.as_ref().and_then(|np| np.track_id).and_then(|tid| self.tracks.iter().position(|t| TrackId::from_track(t) == tid))
                    } else { None }
                })?;
                Some((QueueSource::MyMusic, idx))
            }
            Tab::Playlists => {
                if self.selected_playlist.is_some() {
                    let idx = self.selected_index.or_else(|| {
                        let is_current = self.queue_source == QueueSource::Playlist && self.queue_playlist == self.selected_playlist.and_then(|i| self.playlists.get(i)).map(|p| (p.owner_id,p.id));
                        if is_current { self.now_playing.as_ref().and_then(|np| np.track_id).and_then(|tid| self.playlist_tracks.iter().position(|t| TrackId::from_track(t) == tid)) } else { None }
                    })?;
                    Some((QueueSource::Playlist, idx))
                } else {
                    None
                }
            }
            Tab::Search => {
                let idx = self.selected_index.or_else(|| {
                    let is_current = self.queue_source == QueueSource::Search && self.queue_search_query.as_deref() == Some(self.search_query.as_str());
                    if is_current { self.now_playing.as_ref().and_then(|np| np.track_id).and_then(|tid| self.search_tracks.iter().position(|t| TrackId::from_track(t) == tid)) } else { None }
                })?;
                Some((QueueSource::Search, idx))
            }
            Tab::Recommendations => {
                let idx = self.selected_index.or_else(|| {
                    let is_current = self.queue_source == QueueSource::Recommendations;
                    if is_current { self.now_playing.as_ref().and_then(|np| np.track_id).and_then(|tid| self.rec_tracks.iter().position(|t| TrackId::from_track(t) == tid)) } else { None }
                })?;
                Some((QueueSource::Recommendations, idx))
            }
            Tab::Recent => {
                let idx = self.selected_index.or_else(|| {
                    let is_current = self.queue_source == QueueSource::Recent;
                    if is_current { self.now_playing.as_ref().and_then(|np| np.track_id).and_then(|tid| self.recent_tracks.iter().position(|t| TrackId::from_track(t) == tid)) } else { None }
                })?;
                Some((QueueSource::Recent, idx))
            }
        }
    }

    fn register_media_hotkeys(&mut self) {
        let manager = match GlobalHotKeyManager::new() {
            Ok(m) => m,
            Err(e) => {
                self.hotkey_status = format!("{}{}", MEDIA_KEYS_UNAVAILABLE_PREFIX, api::sanitize_output(&format!("{e:#}")));
                return;
            }
        };
        let hotkeys = [
            (MediaHotkey::PlayPause, HotKey::new(None, Code::MediaPlayPause)),
            (MediaHotkey::Stop, HotKey::new(None, Code::MediaStop)),
            (MediaHotkey::Next, HotKey::new(None, Code::MediaTrackNext)),
            (MediaHotkey::Prev, HotKey::new(None, Code::MediaTrackPrevious)),
        ];
        let mut failed: Vec<&str> = Vec::new();
        let mut map: std::collections::HashMap<u32, MediaHotkey> = std::collections::HashMap::new();
        for (kind, hk) in hotkeys {
            let id = hk.id();
            match manager.register(hk) {
                Ok(()) => { map.insert(id, kind); }
                Err(_) => {
                    failed.push(match kind {
                        MediaHotkey::PlayPause => HOTKEY_NAME_PLAY_PAUSE,
                        MediaHotkey::Stop => HOTKEY_NAME_STOP,
                        MediaHotkey::Next => HOTKEY_NAME_NEXT,
                        MediaHotkey::Prev => HOTKEY_NAME_PREV,
                    });
                }
            }
        }
        if !failed.is_empty() {
            self.hotkey_status = format!("{}{}", MEDIA_KEYS_BUSY_PREFIX, failed.join(", "));
        }
        let tx = self.ui_evt_tx.clone();
        let ctx = self.egui_ctx.clone();
        let map = std::sync::Arc::new(map);
        GlobalHotKeyEvent::set_event_handler(Some(move |event: GlobalHotKeyEvent| {
            if event.state != HotKeyState::Pressed { return; }
            if let Some(kind) = map.get(&event.id).copied() {
                let _ = tx.send(UiEvent::MediaKey(kind));
                ctx.request_repaint();
            }
        }));
        self._hotkey_manager = Some(manager);
    }

    fn sync_tray_tooltip(&mut self, tooltip: &str) {
        if self.last_tray_tooltip == tooltip { return; }
        if let Some(tray) = self._tray_icon.as_ref() {
            let _ = tray.set_tooltip(Some(tooltip));
            self.last_tray_tooltip = tooltip.to_string();
        }
    }

    fn tray_tooltip_for_track(artist: &str, title: &str) -> String {
        let mut s = format!("{} - {}", artist, title);
        if s.chars().count() > 60 {
            s = s.chars().take(60).collect();
        }
        s
    }

    fn refresh_my_filter_cache(&mut self) {
        let query = self.my_filter.trim();
        if self.my_filter_cache_key.0 == self.tracks_version && self.my_filter_cache_key.1 == query { return; }
        self.my_filter_cache = filter_indices(&self.tracks, query);
        self.my_filter_cache_key = (self.tracks_version, query.to_string());
    }

    fn clear_my_filter(&mut self) {
        if self.my_filter.is_empty() { return; }
        self.my_filter.clear();
        self.filter_autoload_stopped = false;
        self.my_status.clear();
        self.sync_shuffle_queue();
    }

    fn take_scroll_offset(&mut self, viewport_h: f32, row_pitch: f32) -> Option<f32> {
        let idx = self.scroll_to_track_idx.take()?;
        Some((idx as f32 * row_pitch - viewport_h * 0.5 + row_pitch * 0.5).max(0.0))
    }

    fn track_list_scroll(&mut self, ui: &egui::Ui, row_h: f32) -> egui::ScrollArea {
        let row_pitch = row_h + ui.spacing().item_spacing.y;
        let mut sa = egui::ScrollArea::vertical().auto_shrink([false, false]);
        if let Some(y) = self.take_scroll_offset(ui.available_height(), row_pitch) {
            sa = sa.vertical_scroll_offset(y);
        }
        sa
    }

    fn resolve_pending_jump(&mut self) {
        let Some(tid) = self.pending_jump else { return; };
        if self.now_playing.as_ref().and_then(|np| np.track_id) != Some(tid) {
            self.pending_jump = None;
            return;
        }
        let hit = |list: &[Track]| list.iter().position(|t| TrackId::from_track(t) == tid);
        let idx = match self.active_tab {
            Tab::MyMusic => {
                if self.my_filter.trim().is_empty() {
                    hit(&self.tracks)
                } else {
                    self.refresh_my_filter_cache();
                    self.my_filter_cache.iter().position(|&i| self.tracks.get(i).map(TrackId::from_track) == Some(tid))
                }
            }
            Tab::Playlists => {
                if self.selected_playlist.is_some() { hit(&self.playlist_tracks) } else { None }
            }
            Tab::Search => hit(&self.search_tracks),
            Tab::Recommendations => hit(&self.rec_tracks),
            Tab::Recent => hit(&self.recent_tracks),
        };
        if let Some(i) = idx {
            self.pending_jump = None;
            self.scroll_to_track_idx = Some(i);
            return;
        }
        let still_loading = match self.active_tab {
            Tab::MyMusic => self.loading_tracks || self.tracks_count.is_none(),
            Tab::Playlists => self.loading_playlist_tracks || self.playlist_tracks_count.is_none(),
            Tab::Search => self.loading_search,
            Tab::Recommendations => self.rec_loading,
            Tab::Recent => false,
        };
        if !still_loading { self.pending_jump = None; }
    }

    fn jump_to_current_track(&mut self) {
        let Some(tid) = self.now_playing.as_ref().and_then(|np| np.track_id) else { return; };
        let hit = |list: &[Track]| list.iter().position(|t| TrackId::from_track(t) == tid);
        let visible = match self.active_tab {
            Tab::MyMusic => {
                if self.my_filter.trim().is_empty() {
                    hit(&self.tracks)
                } else {
                    self.refresh_my_filter_cache();
                    self.my_filter_cache.iter().position(|&i| self.tracks.get(i).map(TrackId::from_track) == Some(tid))
                }
            }
            Tab::Playlists => {
                if self.selected_playlist.is_some() { hit(&self.playlist_tracks) } else { None }
            }
            Tab::Search => hit(&self.search_tracks),
            Tab::Recommendations => hit(&self.rec_tracks),
            Tab::Recent => hit(&self.recent_tracks),
        };
        if let Some(i) = visible {
            self.scroll_to_track_idx = Some(i);
            return;
        }
        if self.active_tab == Tab::MyMusic && !self.my_filter.trim().is_empty()
            && let Some(i) = hit(&self.tracks) {
                self.clear_my_filter();
                self.scroll_to_track_idx = Some(i);
                return;
            }
        match self.queue_source {
            QueueSource::MyMusic => {
                if let Some(i) = hit(&self.tracks) {
                    self.clear_my_filter();
                    self.active_tab = Tab::MyMusic;
                    self.scroll_to_track_idx = Some(i);
                }
            }
            QueueSource::Playlist => {
                let Some(qp) = self.queue_playlist else { return; };
                let Some(pidx) = self.playlists.iter().position(|p| (p.owner_id, p.id) == qp) else { return; };
                if self.selected_playlist != Some(pidx) { self.open_playlist(pidx); }
                self.active_tab = Tab::Playlists;
                if let Some(i) = hit(&self.playlist_tracks) {
                    self.scroll_to_track_idx = Some(i);
                } else {
                    self.pending_jump = Some(tid);
                }
            }
            QueueSource::Search => {
                self.active_tab = Tab::Search;
                if let Some(i) = hit(&self.search_tracks) { self.scroll_to_track_idx = Some(i); }
            }
            QueueSource::Recommendations => {
                self.active_tab = Tab::Recommendations;
                if let Some(i) = hit(&self.rec_tracks) { self.scroll_to_track_idx = Some(i); }
            }
            QueueSource::Recent => {
                self.active_tab = Tab::Recent;
                if let Some(i) = hit(&self.recent_tracks) { self.scroll_to_track_idx = Some(i); }
            }
        }
    }

    fn build_tray(&mut self) {
        let icon = match make_tray_icon() {
            Ok(i) => i,
            Err(e) => { self.hotkey_status = format!("{}{}", TRAY_UNAVAILABLE_PREFIX, api::sanitize_output(&format!("{e:#}"))); return; }
        };
        let show = MenuItem::new("\u{041F}\u{043E}\u{043A}\u{0430}\u{0437}\u{0430}\u{0442}\u{044C}", true, None);
        let playpause = MenuItem::new("\u{041F}\u{0430}\u{0443}\u{0437}\u{0430} / \u{0418}\u{0433}\u{0440}\u{0430}\u{0442}\u{044C}", true, None);
        let next = MenuItem::new("\u{0421}\u{043B}\u{0435}\u{0434}\u{0443}\u{044E}\u{0449}\u{0438}\u{0439}", true, None);
        let quit = MenuItem::new("\u{0412}\u{044B}\u{0445}\u{043E}\u{0434}", true, None);
        self.tray_menu_show_id = show.id().0.clone();
        self.tray_menu_playpause_id = playpause.id().0.clone();
        self.tray_menu_next_id = next.id().0.clone();
        self.tray_menu_quit_id = quit.id().0.clone();
        let menu = Menu::new();
        let _ = menu.append(&show);
        let _ = menu.append(&playpause);
        let _ = menu.append(&next);
        let _ = menu.append(&quit);
        let tray = match TrayIconBuilder::new()
            .with_tooltip(theme::APP_NAME)
            .with_icon(icon)
            .with_menu(Box::new(menu))
            .with_menu_on_left_click(false)
            .build() {
            Ok(t) => t,
            Err(e) => { self.hotkey_status = format!("{}{}", TRAY_UNAVAILABLE_PREFIX, api::sanitize_output(&format!("{e:#}"))); return; }
        };

        let tx = self.ui_evt_tx.clone();
        let ctx = self.egui_ctx.clone();
        TrayIconEvent::set_event_handler(Some(move |event: TrayIconEvent| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                let _ = tx.send(UiEvent::TrayClick(MouseButton::Left, MouseButtonState::Up));
                ctx.request_repaint();
            }
        }));
        let tx = self.ui_evt_tx.clone();
        let ctx = self.egui_ctx.clone();
        MenuEvent::set_event_handler(Some(move |event: MenuEvent| {
            let _ = tx.send(UiEvent::TrayMenu(event.id().0.clone()));
            ctx.request_repaint();
        }));
        self._tray_icon = Some(tray);
    }

    fn save_last_played_track(&mut self, track: &Track) {
        storage::record_played(track);
        push_live_recent(&mut self.recent_tracks, track);
    }

    fn resolve_restored_track(&mut self) {
        if self.restored_track_pending { return; }
        let Some(saved) = self.restored_track.clone() else { return; };
        if !self.logged_in || self.token.trim().is_empty() { return; }
        self.restored_track_pending = true;
        self.status = "\u{0417}\u{0430}\u{0433}\u{0440}\u{0443}\u{0437}\u{043A}\u{0430}\u{2026}".to_string();
        self.status_expires_at = None;
        let token = self.token.clone();
        let ua = self.ua.clone();
        let tx = self.ui_evt_tx.clone();
        let ctx = self.egui_ctx.clone();
        let audios = format!("{}_{}", saved.owner_id, saved.id);
        std::thread::spawn(move || {
            let res = (|| -> anyhow::Result<Track> {
                let client = api::build_client(&ua)?;
                let items: Vec<serde_json::Value> = api::vk_call(&client, &token, "audio.getById", &[("audios", audios.as_str())])?;
                let item = items.into_iter().next().ok_or_else(|| anyhow::anyhow!("track unavailable"))?;
                let track = Track::from_value(&item);
                if !track.is_playable() {
                    anyhow::bail!("track unavailable");
                }
                Ok(track)
            })();
            match res {
                Ok(track) => { let _ = tx.send(UiEvent::RestoredTrackResolved { track }); }
                Err(_) => { let _ = tx.send(UiEvent::RestoredTrackUnavailable(SAVED_TRACK_UNAVAILABLE_TEXT.to_string())); }
            }
            ctx.request_repaint();
        });
    }

    fn toggle_mute(&mut self) {
        if self.volume <= 0.0 {
            if let Some(previous) = self.volume_before_mute.take().filter(|&v| v > 0.0) {
                self.volume = previous.clamp(0.0, 1.0);
            } else {
                self.volume = 0.5;
                storage::save_volume(self.volume);
            }
        } else {
            self.volume_before_mute = Some(self.volume.clamp(0.0, 1.0)).filter(|&v| v > 0.0);
            self.volume = 0.0;
        }
        let _ = self.cmd_tx.send(PlayerCmd::SetVolume(self.volume));
    }

    fn toggle_play_pause(&mut self) {
        if self.now_playing.is_some() {
            let _ = self.cmd_tx.send(PlayerCmd::PauseResume);
        } else if self.restored_track.is_some() {
            self.resolve_restored_track();
        }
    }

    fn commit_seek(&mut self, target: u64) {
        if let Some(np) = self.now_playing.as_mut() {
            np.base_secs = target as f64;
            np.started_at = if np.paused { None } else { Some(Instant::now()) };
        }
        self.seek_drag = None;
        let _ = self.cmd_tx.send(PlayerCmd::Seek(target));
    }

    fn handle_media_hotkey(&mut self, kind: MediaHotkey) {
        match kind {
            MediaHotkey::PlayPause => {
                self.toggle_play_pause();
            }
            MediaHotkey::Stop => { let _ = self.cmd_tx.send(PlayerCmd::Stop); }
            MediaHotkey::Next => { self.play_next(); }
            MediaHotkey::Prev => { self.play_prev(); }
        }
    }

    fn handle_keyboard(&mut self, ctx: &egui::Context) {
        let (find, escape) = ctx.input(|i| (
            i.modifiers.command && i.key_pressed(egui::Key::F),
            i.key_pressed(egui::Key::Escape),
        ));
        if find && self.logged_in && matches!(self.active_tab, Tab::MyMusic | Tab::Search) {
            self.focus_field = true;
        }
        if escape && !egui::Popup::is_any_open(ctx) {
            match self.active_tab {
                Tab::MyMusic if !self.my_filter.is_empty() => self.clear_my_filter(),
                Tab::Playlists if self.selected_playlist.is_some() => {
                    self.selected_playlist = None;
                    self.selected_index = None;
                }
                Tab::Search => self.search_input.clear(),
                _ => {}
            }
        }
        let wants_keyboard = ctx.egui_wants_keyboard_input();
        if wants_keyboard {
            return;
        }
        let mut play_selected = false;
        let mut pause_resume = false;
        let mut seek_delta = None;
        let mut m_pressed = false;
        ctx.input_mut(|i| {
            if i.consume_key(egui::Modifiers::NONE, egui::Key::Enter) { play_selected = true; }
            if i.consume_key(egui::Modifiers::NONE, egui::Key::Space) { pause_resume = true; }
            if i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowRight) { seek_delta = Some(5); }
            if i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowLeft) { seek_delta = Some(-5); }
            m_pressed = i.key_pressed(egui::Key::M) && i.modifiers == egui::Modifiers::NONE;
        });
        let mute_toggle = should_toggle_mute(m_pressed, wants_keyboard);
        if play_selected
            && let Some((src, idx)) = self.selected_or_playing_for_current_list() {
                self.play_from_list(src, idx);
            }
        if pause_resume {
            self.toggle_play_pause();
        }
        if mute_toggle {
            self.toggle_mute();
        }
        if let Some(delta) = seek_delta {
            let target = self.now_playing.as_ref().and_then(|np| {
                np.duration_secs.filter(|&d| d > 0).map(|duration| {
                    let pos = np.position_secs();
                    (pos as i64 + delta).clamp(0, duration as i64) as u64
                })
            });
            if let Some(target) = target {
                self.commit_seek(target);
            }
        }
    }
    fn refresh_my_music_after_add(&mut self) {
        self.tracks.clear();
        self.tracks_version += 1;
        self.tracks_count = None;
        self.next_offset = 0;
        self.loading_tracks = false;
        self.filter_autoload_stopped = false;
        self.my_status.clear();
        self.request_tracks_load();
    }

        fn append_recommendations(&mut self, replace: bool, items: Vec<Track>) {
        self.rec_loading = false;
        self.rec_loaded_once = true;
        if replace {
            let mut seen: std::collections::HashSet<TrackId> = std::collections::HashSet::new();
            let mut fresh: Vec<Track> = Vec::with_capacity(items.len());
            for t in items {
                let tid = TrackId::from_track(&t);
                if seen.insert(tid) { fresh.push(t); }
            }
            self.rec_tracks = fresh;
            self.rec_no_more = false;
            self.rec_status.clear();
            // keep playing track and queue intact for QueueSource::Recommendations
            return;
        }
        let mut added = 0usize;
        let mut existing: std::collections::HashSet<TrackId> = self.rec_tracks.iter().map(TrackId::from_track).collect();
        for t in items {
            let tid = TrackId::from_track(&t);
            if existing.insert(tid) {
                self.rec_tracks.push(t);
                added += 1;
            }
        }
        if added == 0 {
            self.rec_no_more = true;
            self.rec_status = "\u{0411}\u{043E}\u{043B}\u{044C}\u{0448}\u{0435} \u{043D}\u{0435}\u{0442} \u{0440}\u{0435}\u{043A}\u{043E}\u{043C}\u{0435}\u{043D}\u{0434}\u{0430}\u{0446}\u{0438}\u{0439}".to_string();
        } else {
            self.rec_status.clear();
        }
        if self.queue_source == QueueSource::Recommendations {
            self.queue = self.rec_tracks.clone();
        }
    }
fn remove_track_locally(&mut self, track_id: TrackId) {
        let before = self.tracks.len();
        self.tracks.retain(|t| TrackId::from_track(t) != track_id);
        self.tracks_version += 1;
        if self.tracks.len() < before && self.next_offset > 0 {
            // The server list shifted up by one; an in-flight page was asked with the old offset.
            self.next_offset -= 1;
            if self.loading_tracks {
                self.requests.begin(LoadSource::Tracks);
                self.loading_tracks = false;
            }
        }
        if let Some(c) = self.tracks_count.as_mut() {
            *c = c.saturating_sub(1);
        }
        if self.queue_source == QueueSource::MyMusic {
            self.queue.retain(|t| TrackId::from_track(t) != track_id);
        }
        if let Some(sel) = self.selected_index
            && sel >= self.tracks.len() {
                self.selected_index = if self.tracks.is_empty() { None } else { Some(self.tracks.len() - 1) };
            }
    }

    fn track_is_mine(&self, track: &Track) -> bool {
        self.my_user_id.map(|id| track.owner_id == id).unwrap_or(false)
    }

    fn ensure_my_user_id(&mut self) {
        if self.my_user_id.is_some() || self.my_user_id_pending || self.my_user_id_failed || !self.logged_in { return; }
        self.my_user_id_pending = true;
        let request_id = self.requests.begin(LoadSource::UserId);
        let token = self.token.clone();
        let ua = self.ua.clone();
        let tx = self.ui_evt_tx.clone();
        let ctx = self.egui_ctx.clone();
        std::thread::spawn(move || {
            let res = (|| -> anyhow::Result<i64> {
                let client = api::build_client(&ua)?;
                let users: Vec<serde_json::Value> = api::vk_call(&client, &token, "users.get", &[])?;
                let user = users.first().ok_or_else(|| anyhow::anyhow!("users.get returned no user"))?;
                user.get("id").and_then(serde_json::Value::as_i64).ok_or_else(|| anyhow::anyhow!("users.get missing id"))
            })();
            match res {
                Ok(id) => { let _ = tx.send(UiEvent::MyUserId { request_id, id }); }
                Err(e) => {
                    let auth = api::is_auth_error(&e);
                    let msg = api::sanitize_output(&format!("{e:#}"));
                    let _ = tx.send(UiEvent::LoadError { source: LoadSource::UserId, request_id, msg, auth });
                }
            }
            ctx.request_repaint();
        });
    }
    fn set_transient_status(&mut self, msg: impl Into<String>, secs: u64) {
        self.status = msg.into();
        self.status_expires_at = Some(Instant::now() + Duration::from_secs(secs));
    }
    fn clear_status(&mut self) {
        self.status.clear();
        self.status_expires_at = None;
    }
    fn handle_events(&mut self, ctx: &egui::Context) {
        let close_requested = ctx.input(|i| i.viewport().close_requested());
        if close_requested && !self.quit_requested {
            self.persist_window_geometry(ctx);
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
            self.on_window_hidden();
        }
        while let Ok(evt) = self.ui_evt_rx.try_recv() {
            match evt {
                UiEvent::TracksLoaded { request_id, offset, count, items } => {
                    if !self.requests.is_current(LoadSource::Tracks, request_id) { continue; }
                    if offset == self.next_offset {
                        let old_offset = self.next_offset;
                        let no_progress = items.is_empty();
                        let added = items.len();
                        self.next_offset += added;
                        if offset == 0 {
                            self.tracks = items;
                        } else {
                            self.tracks.extend(items);
                        }
                        self.tracks_version += 1;
                        if let Some(c) = count { self.tracks_count = Some(c); }
                        if no_progress { self.tracks_count = Some(self.next_offset as u64); }
                        self.loading_tracks = false;
                        self.my_status.clear();
                        if no_progress || self.next_offset == old_offset {
                            self.filter_autoload_stopped = true;
                        }
                        if !self.credentials_saved {
                            match storage::save_credentials(&self.token, &self.ua) {
                                Ok(()) => {
                                    self.credentials_saved = true;
                                    self.using_saved_credentials = false;
                                }
                                Err(e) => {
                                    crate::log_status_error(&format!("credentials: {e:#}"));
                                    self.status = CREDENTIALS_SAVE_ERROR_TEXT.to_string();
                                    self.status_expires_at = None;
                                }
                            }
                        }
                        if self.queue_source == QueueSource::MyMusic && self.my_filter.trim().is_empty() {
                            self.queue = self.tracks.clone();
                        }
                        if offset == 0 {
                            self.persist_tracks_cache();
                        }
                    }
                }
                UiEvent::PlaylistsLoaded { request_id, offset, count, items } => {
                    if !self.requests.is_current(LoadSource::Playlists, request_id) { continue; }
                    if offset == self.playlists_offset {
                        let added = items.len();
                        self.playlists_offset += added;
                        if offset == 0 {
                            let open = self.selected_playlist.and_then(|i| self.playlists.get(i)).map(|p| (p.owner_id, p.id));
                            self.playlists = items;
                            self.selected_playlist = open.and_then(|key| self.playlists.iter().position(|p| (p.owner_id, p.id) == key));
                        } else {
                            self.playlists.extend(items);
                        }
                        if let Some(c) = count { self.playlists_count = Some(c); }
                        if added == 0 { self.playlists_count = Some(self.playlists_offset as u64); }
                        self.loading_playlists = false;
                        self.playlists_status.clear();
                        if offset == 0 {
                            self.persist_playlists_cache();
                        }
                    }
                }
                UiEvent::PlaylistTracksLoaded { request_id, playlist_id, owner_id, offset, count, items } => {
                    if !self.requests.is_current(LoadSource::PlaylistTracks, request_id) { continue; }
                    let current = self.selected_playlist.and_then(|i| self.playlists.get(i)).map(|p| (p.owner_id, p.id));
                    if current == Some((owner_id, playlist_id)) && offset == self.playlist_tracks_offset {
                        let added = items.len();
                        self.playlist_tracks_offset += added;
                        self.playlist_tracks.extend(items);
                        if let Some(c) = count { self.playlist_tracks_count = Some(c); }
                        if added == 0 { self.playlist_tracks_count = Some(self.playlist_tracks_offset as u64); }
                        self.loading_playlist_tracks = false;
                        self.playlist_status.clear();
                        if self.queue_source == QueueSource::Playlist && self.queue_playlist == Some((owner_id, playlist_id)) {
                            self.queue = self.playlist_tracks.clone();
                        }
                    }
                }
                UiEvent::SearchLoaded { query, request_id, offset, count, items } => {
                    if !self.requests.is_current(LoadSource::Search, request_id) { continue; }
                    if query == self.search_query && offset == self.search_offset {
                        let added = items.len();
                        self.search_offset += added;
                        self.search_tracks.extend(items);
                        if let Some(c) = count { self.search_count = Some(c); }
                        if added == 0 { self.search_count = Some(self.search_offset as u64); }
                        self.loading_search = false;
                        self.search_status.clear();
                        if self.queue_source == QueueSource::Search && self.queue_search_query.as_deref() == Some(self.search_query.as_str()) {
                            self.queue = self.search_tracks.clone();
                        }
                    }
                }
                UiEvent::RecommendationsLoaded { request_id, replace, items } => {
                    if !self.requests.is_current(LoadSource::Recommendations, request_id) { continue; }
                    let was_waiting_next = self.rec_waiting_next;
                    let cur = self.now_playing.as_ref().and_then(|np| np.track_id);
                    self.append_recommendations(replace, items);
                    if was_waiting_next {
                        self.rec_waiting_next = false;
                        if self.queue_source == QueueSource::Recommendations {
                            self.sync_shuffle_queue();
                            let next = if let Some(cur_id) = cur {
                                if self.shuffle {
                                    self.shuffle_next_id(cur_id)
                                } else {
                                    self.find_next_playable_id(cur_id, 1)
                                }
                            } else {
                                None
                            };
                            if let Some(next) = next {
                                if self.shuffle { self.start_shuffle_track(next); } else { self.play_track_id(next); }
                            } else if self.rec_no_more {
                                self.now_playing = None;
                            } else {
                                self.retry_recommendations_after_empty();
                            }
                        }
                    }
                }
                UiEvent::CoverLoaded { url, image, dominant_color } => {
                    match image {
                        Some(image) => {
                            self.cover_seq = self.cover_seq.wrapping_add(1);
                            let name = format!("cover{}", self.cover_seq);
                            let texture = ctx.load_texture(name, image, egui::TextureOptions::LINEAR);
                            self.cover_cache.insert_ready(url, texture, dominant_color);
                        }
                        None => self.cover_cache.mark_failed(&url),
                    }
                }
                UiEvent::UpdateAvailable(info) => {
                    let manual = self.update_check_manual;
                    self.update_check_manual = false;
                    self.update_downloading = false;
                    self.update_failed = false;
                    if manual {
                        self.set_transient_status(format!("{}{}", UPDATE_AVAILABLE_PREFIX, info.version), 5);
                    }
                    self.update_info = Some(info);
                }
                UiEvent::UpdateCheckUpToDate => {
                    let manual = self.update_check_manual;
                    self.update_check_manual = false;
                    self.update_downloading = false;
                    self.update_info = None;
                    if manual {
                        self.set_transient_status(UPDATE_UP_TO_DATE_TEXT, 4);
                    }
                }
                UiEvent::UpdateError(msg) => {
                    let manual = self.update_check_manual;
                    self.update_check_manual = false;
                    self.update_downloading = false;
                    let safe = api::sanitize_output(&msg);
                    crate::log_status_error(&format!("update: {safe}"));
                    self.update_failed = manual || self.update_info.is_some();
                    if self.update_failed {
                        self.set_transient_status(UPDATE_FAILED_TEXT, 5);
                    }
                }
                UiEvent::UpdateReadyToRestart => {
                    self.quit_requested = true;
                    self.persist_window_geometry(ctx);
                    storage::flush();
                    let _ = self.cmd_tx.send(PlayerCmd::Shutdown);
                    self._tray_icon.take();
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
                UiEvent::MediaKey(kind) => {
                    self.handle_media_hotkey(kind);
                }
                UiEvent::TrayClick(MouseButton::Left, MouseButtonState::Up) => {
                    let minimized = ctx.input(|i| i.viewport().minimized.unwrap_or(false));
                    if self.window_hidden || minimized {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                        ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                        self.window_hidden = false;
                    } else {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
                        self.on_window_hidden();
                    }
                }
                UiEvent::TrayClick(_, _) => {}
                UiEvent::TrayMenu(id) => {
                    if id == self.tray_menu_show_id {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                        ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                        self.window_hidden = false;
                    } else if id == self.tray_menu_playpause_id {
                        self.handle_media_hotkey(MediaHotkey::PlayPause);
                    } else if id == self.tray_menu_next_id {
                        self.play_next();
                    } else if id == self.tray_menu_quit_id {
                        self.quit_requested = true;
                        self.persist_window_geometry(ctx);
                        storage::flush();
                        let _ = self.cmd_tx.send(PlayerCmd::Shutdown);
                        self._tray_icon.take();
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                }
                UiEvent::ShowWindow => {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                    self.window_hidden = false;
                }
                UiEvent::RestoredTrackResolved { track } => {
                    if !std::mem::take(&mut self.restored_track_pending) { continue; }
                    self.clear_status();
                    self.restored_track = Some(track.clone());
                    self.set_queue_for_my_music();
                    self.sync_shuffle_queue();
                    self.mark_shuffle_played(TrackId::from_track(&track));
                    self.pending_play_track_id = Some(TrackId::from_track(&track));
                    let _ = self.cmd_tx.send(PlayerCmd::PlayTrack { track });
                }
                UiEvent::RestoredTrackUnavailable(msg) => {
                    if !std::mem::take(&mut self.restored_track_pending) { continue; }
                    self.restored_track = None;
                    crate::log_status_error(&msg);
                    self.status = msg;
                    self.status_expires_at = None;
                }
                UiEvent::RecentResolved { items, unavailable, network_failed, halt } => {
                    self.recent_resolving = false;
                    merge_resolved_recent(&mut self.recent_tracks, &items);
                    self.recent_unavailable.extend(unavailable);
                    if let Some(msg) = halt {
                        self.status = msg;
                        self.status_expires_at = None;
                    } else if !network_failed {
                        self.recent_resolve_done = true;
                    }
                }
                UiEvent::RecentClickResolved { tid, result } => {
                    if self.recent_click_inflight != Some(tid) {
                        // The user picked something else or logged out: keep the data, do not play.
                        if let Ok(track) = result && track.is_playable() {
                            merge_resolved_recent(&mut self.recent_tracks, std::slice::from_ref(&track));
                        }
                        continue;
                    }
                    self.recent_click_inflight = None;
                    match result {
                        Ok(track) if track.is_playable() => {
                            merge_resolved_recent(&mut self.recent_tracks, std::slice::from_ref(&track));
                            self.clear_status();
                            if let Some(idx) = self.recent_tracks.iter().position(|t| TrackId::from_track(t) == tid) {
                                self.play_from_list(QueueSource::Recent, idx);
                            }
                        }
                        Ok(_) => {
                            self.status = SAVED_TRACK_UNAVAILABLE_TEXT.to_string();
                            self.status_expires_at = None;
                        }
                        Err(msg) => {
                            self.status = msg;
                            self.status_expires_at = None;
                        }
                    }
                }
                UiEvent::AddDone { track_id } => {
                    self.add_states.insert(track_id, AddState::Done);
                    self.refresh_my_music_after_add();
                }
                UiEvent::AddError { track_id, msg, auth } => {
                    crate::log_status_error(&msg);
                    if self.using_saved_credentials && auth {
                        self.logout_to_login(Some(TOKEN_EXPIRED_TEXT.to_string()));
                    } else {
                        let text = action_error_text(ADD_FAILED_TEXT, &msg);
                        self.add_states.insert(track_id, AddState::Error(text.clone()));
                        self.set_transient_status(text, 6);
                    }
                }
                UiEvent::DeleteDone { track_id } => {
                    self.delete_states.remove(&track_id);
                    self.remove_track_locally(track_id);
                    self.add_states.remove(&track_id);
                }
                UiEvent::DeleteError { track_id, msg, auth } => {
                    self.delete_states.insert(track_id, DeleteState::Idle);
                    crate::log_status_error(&msg);
                    if self.using_saved_credentials && auth {
                        self.logout_to_login(Some(TOKEN_EXPIRED_TEXT.to_string()));
                    } else {
                        self.set_transient_status(action_error_text(DELETE_FAILED_TEXT, &msg), 6);
                    }
                }
                UiEvent::MyUserId { request_id, id } => {
                    if !self.requests.is_current(LoadSource::UserId, request_id) { continue; }
                    self.my_user_id = Some(id);
                    self.my_user_id_pending = false;
                    self.my_user_id_failed = false;
                }
                UiEvent::LoadError { source, request_id, msg, auth } => {
                    if !self.requests.is_current(source, request_id) { continue; }
                    crate::log_status_error(&msg);
                    if source != LoadSource::UserId && self.using_saved_credentials && auth {
                        self.logout_to_login(Some(TOKEN_EXPIRED_TEXT.to_string()));
                        continue;
                    }
                    let text = action_error_text(LIST_LOAD_FAILED_TEXT, &msg);
                    match source {
                        LoadSource::UserId => {
                            self.my_user_id_pending = false;
                            self.my_user_id_failed = true;
                        }
                        LoadSource::Tracks => {
                            self.loading_tracks = false;
                            self.filter_autoload_stopped = true;
                            self.my_status = if self.my_filter.trim().is_empty() { text } else { FILTER_AUTOLOAD_ERROR_TEXT.to_string() };
                        }
                        LoadSource::Playlists => {
                            self.loading_playlists = false;
                            self.playlists_status = text;
                        }
                        LoadSource::PlaylistTracks => {
                            self.loading_playlist_tracks = false;
                            self.playlist_status = text;
                        }
                        LoadSource::Search => {
                            self.loading_search = false;
                            self.search_status = text;
                        }
                        LoadSource::Recommendations => {
                            self.rec_loading = false;
                            self.rec_waiting_next = false;
                            self.rec_status = text;
                        }
                    }
                }
            }
        }
        if !self.my_filter.trim().is_empty()
            && !self.loading_tracks
            && !self.filter_autoload_stopped
        {
            let need_more = self.tracks_count.map(|c| (self.next_offset as u64) < c).unwrap_or(false);
            if need_more { self.request_tracks_load(); }
        }
        loop {
            let evt = match self.evt_rx.try_recv() {
                Ok(evt) => evt,
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    if !self.quit_requested && !self.player_channel_closed {
                        self.player_channel_closed = true;
                        self.status = PLAYER_CHANNEL_CLOSED_TEXT.to_string();
                        self.status_expires_at = None;
                        crate::log_status_error("player channel closed");
                        ctx.request_repaint();
                    }
                    break;
                }
            };
            match evt {
                PlayerEvent::Downloading { artist, title, generation } => {
                    self.current_gen = generation;
                    self.status = format!("{DOWNLOADING_PREFIX}{artist} - {title}");
                    self.status_expires_at = None;
                    let tid = self.pending_play_track_id;
                    if let Some(tid) = tid {
                        let duration_secs = self.queue.iter().find(|t| TrackId::from_track(t) == tid)
                            .or_else(|| self.tracks.iter().find(|t| TrackId::from_track(t) == tid))
                            .or_else(|| self.restored_track.as_ref().filter(|t| TrackId::from_track(t) == tid))
                            .and_then(|t| t.duration_secs);
                        self.set_now_playing_loading(&artist, &title, duration_secs, tid);
                    }
                }
                                PlayerEvent::Playing { artist, title, duration_secs, generation } => {
                    self.current_gen = generation;
                    self.clear_status();
                    self.seek_drag = None;
                    let track_id = self.pending_play_track_id.take();
                    let tooltip = Self::tray_tooltip_for_track(&artist, &title);
                    if let Some(tid) = track_id {
                        let t = self.queue.iter().find(|t| TrackId::from_track(t) == tid).cloned()
                            .or_else(|| self.tracks.iter().find(|t| TrackId::from_track(t) == tid).cloned())
                            .or_else(|| self.restored_track.clone().filter(|t| TrackId::from_track(t) == tid));
                        let save_t = t.unwrap_or_else(|| Track { artist: artist.clone(), title: title.clone(), duration_secs, url: None, owner_id: tid.owner_id, id: tid.id, access_key: None, fallback_url: None, cover_small: None, cover_medium: None });
                        self.restored_track = Some(save_t.clone());
                        self.save_last_played_track(&save_t);
                    }
                    self.now_playing = Some(NowPlaying {
                        artist, title, base_secs: 0.0, started_at: Some(Instant::now()), duration_secs, paused: false,
                        track_id,
                    });
                    self.sync_tray_tooltip(&tooltip);
                    self.preload_next();
                }
                PlayerEvent::Paused { artist, title, position_secs, duration_secs } => {
                    let track_id = self.now_playing.as_ref().and_then(|np| np.track_id).or(self.pending_play_track_id);
                    let tooltip = Self::tray_tooltip_for_track(&artist, &title);
                    self.now_playing = Some(NowPlaying { artist, title, base_secs: position_secs as f64, started_at: None, duration_secs, paused: true, track_id });
                    self.sync_tray_tooltip(&tooltip);
                }
                PlayerEvent::Resumed { artist, title, position_secs, duration_secs } => {
                    let track_id = self.now_playing.as_ref().and_then(|np| np.track_id).or(self.pending_play_track_id);
                    let tooltip = Self::tray_tooltip_for_track(&artist, &title);
                    self.now_playing = Some(NowPlaying { artist, title, base_secs: position_secs as f64, started_at: Some(Instant::now()), duration_secs, paused: false, track_id });
                    self.sync_tray_tooltip(&tooltip);
                }
                PlayerEvent::Stopped => {
                    self.now_playing = None;
                    self.pending_play_track_id = None;
                    self.current_gen = 0;
                    self.sync_tray_tooltip(theme::APP_NAME);
                }
                PlayerEvent::Ended { generation } => {
                    if generation == self.current_gen {
                        self.play_next_autoplay();
                    }
                }
                PlayerEvent::Volume(vol) => { self.volume = vol.clamp(0.0, 1.0); }
                PlayerEvent::Saved { path } => {
                    self.set_transient_status(format!("{SAVE_DONE_PREFIX}{path}"), 5);
                }
                PlayerEvent::SaveError(msg) => {
                    crate::log_status_error(&msg);
                    self.status = msg;
                    self.status_expires_at = None;
                }
                PlayerEvent::Error(msg) => {
                    self.pending_play_track_id = None;
                    self.now_playing = None;
                    self.sync_tray_tooltip(theme::APP_NAME);
                    crate::log_status_error(&msg);
                    self.status = msg;
                    self.status_expires_at = None;
                }
            }
        }
        let minimized = ctx.input(|i| i.viewport().minimized.unwrap_or(false));
        let now = Instant::now();
        if let Some(exp) = self.status_expires_at {
            if now >= exp {
                self.clear_status();
            } else if !self.window_hidden && !minimized {
                ctx.request_repaint_after(exp - now);
            }
        }
        if !self.window_hidden && !minimized
            && let Some(np) = self.now_playing.as_ref()
                && !np.paused {
                    ctx.request_repaint_after(np.time_until_next_sec());
                }
    }
    fn login_now(&mut self) {
        if let Some(token) = api::extract_access_token(&self.login_input) {
            if self.ua.trim().is_empty() {
                self.ua = DEFAULT_ANDROID_UA.to_string();
            }
            self.token = token;
            self.logged_in = true;
            self.login_input.clear();
            self.clear_status();
            self.tracks.clear();
            self.tracks_version += 1;
            self.tracks_count = None;
            self.next_offset = 0;
            self.filter_autoload_stopped = false;
            self.my_status.clear();
            self.using_saved_credentials = false;
            self.credentials_saved = false;
            self.request_tracks_load();
        } else {
            self.status = TOKEN_NOT_FOUND_TEXT.to_string();
            self.status_expires_at = None;
        }
    }

    fn login_ui(&mut self, ui: &mut egui::Ui) {
        let available = ui.available_rect_before_wrap();
        let card_w = 480.0f32.min(available.width() - 48.0).max(280.0);
        let inner_w = (card_w - 48.0).max(1.0);
        let top_gap = ((available.height() - LOGIN_CARD_ESTIMATE_H) * 0.5).max(0.0);

        egui::ScrollArea::vertical().hscroll(false).show(ui, |ui| {
            ui.vertical_centered(|ui| {
                ui.set_width(card_w);
                ui.add_space(top_gap);
                egui::Frame::new()
                    .fill(theme::SURFACE)
                    .stroke(egui::Stroke::new(1.0, theme::HAIRLINE))
                    .corner_radius(egui::CornerRadius::same(theme::RADIUS_MD))
                    .shadow(egui::epaint::Shadow {
                        offset: [0, 12],
                        blur: 32,
                        spread: 0,
                        color: egui::Color32::from_black_alpha(150),
                    })
                    .inner_margin(egui::Margin::symmetric(26, 20))
                    .show(ui, |ui| {
                        ui.vertical(|ui| {
                            ui.set_width(inner_w);

                            ui.horizontal(|ui| {
                                let (mark_rect, _) = ui.allocate_exact_size(egui::vec2(30.0, 20.0), egui::Sense::hover());
                                draw_brand_mark(ui.painter(), mark_rect);
                                ui.add_space(8.0);
                                let (name_rect, _) = ui.allocate_exact_size(egui::vec2(inner_w - 38.0, 20.0), egui::Sense::hover());
                                ui.painter().text(
                                    egui::pos2(name_rect.min.x, name_rect.center().y),
                                    egui::Align2::LEFT_CENTER,
                                    theme::APP_NAME,
                                    theme::semibold_font(18.0),
                                    theme::TEXT,
                                );
                            });
                            ui.add_space(10.0);
                            ui.separator();
                            ui.add_space(12.0);

                            ui.add(egui::Label::new(
                                egui::RichText::new(LOGIN_HEADING).font(theme::semibold_font(22.0)).color(theme::TEXT),
                            ).selectable(false).wrap());
                            ui.add_space(4.0);
                            ui.add(egui::Label::new(
                                egui::RichText::new(LOGIN_SUBHEADING).size(12.0).color(theme::MUTED.lerp_to_gamma(theme::TEXT, 0.35)),
                            ).selectable(false).wrap());
                            ui.add_space(12.0);

                            login_step_row(ui, 1, LOGIN_STEP_ONE);
                            ui.add_space(LOGIN_STEP_ROW_GAP);
                            login_step_row(ui, 2, LOGIN_STEP_TWO);
                            ui.add_space(LOGIN_STEP_ROW_GAP);
                            login_step_row(ui, 3, LOGIN_STEP_THREE);
                            ui.add_space(10.0);

                            let button_gap = 10.0;
                            let button_w = 140.0f32.min(inner_w);
                            ui.horizontal_wrapped(|ui| {
                                let (open_rect, _) = ui.allocate_exact_size(egui::vec2(button_w, 34.0), egui::Sense::hover());
                                if primary_pill_button(ui, open_rect, "login.open", LOGIN_OPEN_LABEL)
                                    && std::process::Command::new("rundll32")
                                        .args(["url.dll,FileProtocolHandler", api::AUTH_URL])
                                        .spawn()
                                        .is_err()
                                    {
                                        self.status = BROWSER_OPEN_ERROR_TEXT.to_string();
                                        self.status_expires_at = None;
                                    }
                                ui.add_space(button_gap);
                                let (copy_rect, _) = ui.allocate_exact_size(egui::vec2(button_w, 34.0), egui::Sense::hover());
                                if ghost_pill_button(ui, copy_rect, "login.copy", LOGIN_COPY_LABEL) {
                                    ui.ctx().copy_text(api::AUTH_URL.to_string());
                                }
                            });

                            ui.add_space(10.0);
                            let paste_w = LOGIN_PASTE_BUTTON_W.min(inner_w);
                            let link_w = (inner_w - paste_w - 8.0).max(1.0);
                            let mut submit_on_enter = false;
                            let mut paste_clicked = false;
                            ui.horizontal(|ui| {
                                let (link_rect, _) = ui.allocate_exact_size(egui::vec2(link_w, 34.0), egui::Sense::hover());
                                let link_resp = styled_login_field(
                                    ui,
                                    link_rect,
                                    ui.scope_id().with("login.link"),
                                    &mut self.login_input,
                                    LOGIN_LINK_HINT,
                                    true,
                                );
                                submit_on_enter = link_resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                                ui.add_space(8.0);
                                let (paste_rect, _) = ui.allocate_exact_size(egui::vec2(paste_w, 34.0), egui::Sense::hover());
                                paste_clicked = ghost_pill_button(ui, paste_rect, "login.paste", LOGIN_PASTE_LABEL);
                            });
                            if paste_clicked {
                                ui.ctx().send_viewport_cmd(egui::ViewportCommand::RequestPaste);
                            }

                            ui.add_space(8.0);
                            let (submit_rect, _) = ui.allocate_exact_size(egui::vec2(inner_w, 34.0), egui::Sense::hover());
                            let submit_clicked = primary_pill_button(ui, submit_rect, "login.submit", LOGIN_SUBMIT_LABEL);
                            if submit_clicked || submit_on_enter {
                                self.login_now();
                            }

                            ui.add_space(10.0);
                            let note_color = theme::MUTED.lerp_to_gamma(theme::TEXT, 0.35);
                            ui.add(egui::Label::new(
                                egui::RichText::new(LOGIN_PRIVACY).size(11.5).color(note_color),
                            ).selectable(false).wrap());
                            ui.add_space(6.0);
                            ui.add(egui::Label::new(
                                egui::RichText::new(LOGIN_DISCLAIMER).size(11.5).color(note_color),
                            ).selectable(false).wrap());
                        });
                    });
            });
        });
    }

    fn ensure_cjk_font(&mut self, ctx: &egui::Context, text: &str) {
        let need_cjk = theme::needs_cjk(text);
        let need_indic = theme::needs_indic(text);
        if (!need_cjk || self.cjk_font_loaded) && (!need_indic || self.indic_font_loaded) {
            return;
        }
        if need_cjk { self.cjk_font_loaded = true; }
        if need_indic { self.indic_font_loaded = true; }
        let cjk = if self.cjk_font_loaded { theme::cjk_font_bytes() } else { None };
        let indic = if self.indic_font_loaded { theme::indic_font_bytes() } else { None };
        if cjk.is_some() || indic.is_some() {
            ctx.set_fonts(theme::font_definitions(cjk, indic));
            self.tab_widths = None;
        }
    }

    fn status_line(&mut self, ui: &mut egui::Ui, text: &str, is_error: bool) -> bool {
        let mut display = friendly_status(text);
        if display.is_empty() {
            return false;
        }
        if is_error {
            display = format!("{display} \u{2014} {RETRY_LABEL}");
        }
        self.ensure_cjk_font(ui.ctx(), &display);
        let font = egui::FontId::proportional(11.5);
        let avail = ui.available_width().max(1.0);
        let text_w = measure_label_width(ui, &display, font.clone());
        let w = (text_w + 34.0).min(avail).max(48.0);
        let sense = if is_error { egui::Sense::click() } else { egui::Sense::hover() };
        let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, 24.0), sense);
        let radius = egui::CornerRadius::same(8);
        let fill = if is_error { theme::warn_alpha(20) } else { theme::SURFACE };
        ui.painter().rect_filled(rect, radius, fill);
        ui.painter().rect_stroke(
            rect,
            radius,
            egui::Stroke::new(1.0, if is_error { theme::warn_alpha(84) } else { theme::BORDER }),
            egui::StrokeKind::Inside,
        );
        let dot_color = if is_error { theme::WARN } else { theme::MUTED };
        ui.painter().circle_filled(egui::pos2(rect.min.x + 11.0, rect.center().y), 2.4, dot_color);
        let text_rect = egui::Rect::from_min_max(
            egui::pos2(rect.min.x + 19.0, rect.min.y),
            egui::pos2(rect.max.x - 8.0, rect.max.y),
        );
        let mut text_ui = ui.new_child(egui::UiBuilder::new().max_rect(text_rect).layout(egui::Layout::left_to_right(egui::Align::Center)));
        text_ui.set_min_height(rect.height());
        text_ui.add(egui::Label::new(
            egui::RichText::new(display)
                .font(font)
                .color(if is_error { theme::WARN } else { theme::TEXT_SOFT }),
        ).selectable(false).truncate());
        is_error && resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
    }

    fn list_track(&self, source: QueueSource, i: usize) -> Option<&Track> {
        match source {
            QueueSource::MyMusic => self.tracks.get(i),
            QueueSource::Playlist => self.playlist_tracks.get(i),
            QueueSource::Search => self.search_tracks.get(i),
            QueueSource::Recommendations => self.rec_tracks.get(i),
            QueueSource::Recent => self.recent_tracks.get(i),
        }
    }

    fn on_window_hidden(&mut self) {
        self.window_hidden = true;
        self.cover_cache.drop_ready();
        crate::trim_working_set();
    }

    fn request_cover(&mut self, url: Option<&str>, max_dim: u32) {
        let Some(url) = url else { return; };
        let url = url.trim();
        if url.is_empty() || self.window_hidden { return; }
        if !self.cover_cache.needs_request(url) { return; }
        let minimized = self.egui_ctx.input(|i| i.viewport().minimized.unwrap_or(false));
        if minimized { return; }
        self.cover_cache.mark_loading(url);
        let _ = self.cover_tx.send((url.to_string(), max_dim));
    }

    fn paint_cover(&mut self, ui: &egui::Ui, rect: egui::Rect, url: Option<&str>) {
        let large = rect.width() >= 56.0;
        self.request_cover(url, if large { covers::COVER_CARD_DIM } else { covers::COVER_ROW_DIM });
        let texture = url.and_then(|url| self.cover_cache.texture(url));
        let corner = egui::CornerRadius::same(if large { theme::RADIUS_SM } else { 6 });
        if let Some(texture) = texture {
            egui::Image::new(&texture)
                .fit_to_exact_size(rect.size())
                .corner_radius(corner)
                .paint_at(ui, rect);
        } else {
            ui.painter().rect_filled(rect, corner, theme::SURFACE_HIGH);
            draw_note(ui.painter(), rect, theme::FAINT);
        }
    }

    fn current_cover_medium(&self) -> Option<&str> {
        let tid = self.now_playing.as_ref().and_then(|np| np.track_id)
            .or_else(|| self.restored_track.as_ref().map(TrackId::from_track));
        if let Some(tid) = tid {
            if let Some(t) = self.restored_track.as_ref().filter(|t| TrackId::from_track(t) == tid)
                && t.cover_medium.is_some() { return t.cover_medium.as_deref(); }
            if let Some(t) = self.queue.iter().find(|t| TrackId::from_track(t) == tid)
                && t.cover_medium.is_some() { return t.cover_medium.as_deref(); }
            if let Some(t) = self.tracks.iter().find(|t| TrackId::from_track(t) == tid)
                && t.cover_medium.is_some() { return t.cover_medium.as_deref(); }
        }
        self.restored_track.as_ref().and_then(|t| t.cover_medium.as_deref())
    }

    fn render_playlist_card(&mut self, ui: &mut egui::Ui, i: usize, card: egui::Rect) {
        let Some(playlist) = self.playlists.get(i) else { return; };
        let title = playlist.title.clone();
        let cover = playlist.cover_medium.clone();
        let count = playlist.count;
        let resp = ui.interact(card, ui.make_persistent_id(("playlist.card", i)), egui::Sense::click());
        if resp.hovered() || resp.has_focus() {
            ui.painter().rect_filled(card, egui::CornerRadius::same(theme::RADIUS_MD), theme::ROW_HOVER);
        }
        self.ensure_cjk_font(ui.ctx(), &title);
        let side = card.width() - GRID_CARD_PAD * 2.0;
        let cover_rect = egui::Rect::from_min_size(card.min + egui::vec2(GRID_CARD_PAD, GRID_CARD_PAD), egui::vec2(side, side));
        self.paint_cover(ui, cover_rect, cover.as_deref());
        let mut job = egui::text::LayoutJob::simple(title.clone(), theme::semibold_font(13.0), theme::TEXT, side);
        job.wrap.max_rows = 2;
        let galley = ui.painter().layout_job(job);
        let text_pos = egui::pos2(cover_rect.min.x, cover_rect.max.y + 5.0);
        let count_y = text_pos.y + galley.size().y + 1.0;
        ui.painter().galley(text_pos, galley, theme::TEXT);
        if let Some(count) = count {
            ui.painter().text(
                egui::pos2(text_pos.x, count_y),
                egui::Align2::LEFT_TOP,
                format!("{} {}", count, tracks_word(count)),
                egui::FontId::proportional(12.0),
                theme::MUTED,
            );
        }
        let resp = resp
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_ui(|ui| { ui.label(title.as_str()); });
        if resp.clicked() { self.open_playlist(i); }
    }

    fn render_track_row(&mut self, ui: &mut egui::Ui, i: usize, width: f32, row_h: f32, source: QueueSource, playing_in_this_list: bool) {
        let Some(track) = self.list_track(source, i) else { return; };
        let track_id = TrackId::from_track(track);
        let tid = track_id;
        let playable = track.is_playable();
        let dur = track.duration_secs.map(api::format_mm_ss).unwrap_or_else(|| "--:--".to_string());
        let title_text = track.title.clone();
        let artist_text = track.artist.clone();
        let cover_url = track.cover_small.clone();
        let is_playing = playing_in_this_list;
        let delete_confirm = source == QueueSource::MyMusic
            && matches!(self.delete_states.get(&track_id), Some(DeleteState::Confirm));
        let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, row_h), egui::Sense::click());
        let pointer_over_row = ui.ctx().pointer_latest_pos().is_some_and(|pos| rect.contains(pos));
        let row_hovered = pointer_over_row && playable;
        if playable && pointer_over_row {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }

        let card_rect = rect.shrink2(egui::vec2(ROW_SIDE_INSET, 0.0));
        let corner = egui::CornerRadius::same(theme::RADIUS_ROW);
        if is_playing {
            ui.painter().rect_filled(card_rect, corner, theme::ROW_PLAYING);
        } else if row_hovered || (playable && resp.has_focus()) {
            ui.painter().rect_filled(card_rect, corner, theme::ROW_HOVER);
        }

        let index_rect = egui::Rect::from_min_max(
            egui::pos2(card_rect.min.x, card_rect.min.y),
            egui::pos2(card_rect.min.x + ROW_INDEX_W, card_rect.max.y),
        );
        let cover_size = 40.0;
        let cover_left = card_rect.min.x + ROW_COVER_LEFT;
        let cover_rect = egui::Rect::from_center_size(
            egui::pos2(cover_left + cover_size * 0.5, card_rect.center().y),
            egui::vec2(cover_size, cover_size),
        );
        let duration_w = 46.0;
        let action_w = if delete_confirm { 166.0 } else { 28.0 };
        let duration_rect = egui::Rect::from_min_size(
            egui::pos2(card_rect.max.x - 8.0 - duration_w, card_rect.min.y),
            egui::vec2(duration_w, card_rect.height()),
        );
        let action_rect = egui::Rect::from_min_size(
            egui::pos2(duration_rect.min.x - 8.0 - action_w, card_rect.min.y),
            egui::vec2(action_w, card_rect.height()),
        );
        let text_min_x = cover_rect.max.x + 8.0;
        let text_right = action_rect.min.x - 8.0;
        let text_h = 38.0;
        let text_rect = egui::Rect::from_min_size(
            egui::pos2(text_min_x, card_rect.center().y - text_h * 0.5),
            egui::vec2((text_right - text_min_x).max(40.0), text_h),
        );

        self.paint_cover(ui, cover_rect, cover_url.as_deref());
        self.ensure_cjk_font(ui.ctx(), &title_text);
        self.ensure_cjk_font(ui.ctx(), &artist_text);
        if !playable {
            ui.painter().rect_filled(cover_rect, egui::CornerRadius::same(6), theme::BG.gamma_multiply(0.6));
        }

        let paused = self.now_playing.as_ref().map(|np| np.paused).unwrap_or(false);
        if is_playing {
            draw_playing_marker(ui, index_rect, paused);
        } else {
            ui.painter().text(
                index_rect.center(),
                egui::Align2::CENTER_CENTER,
                format!("{}", i + 1),
                theme::mono_font(11.0),
                if playable { theme::FAINT } else { theme::HAIRLINE },
            );
        }

        let dim = theme::FAINT;
        let title_color = if !playable { dim } else if is_playing { theme::PLAYING } else { theme::TEXT };
        let artist_color = if !playable { dim } else if is_playing { theme::TEXT_SOFT } else { theme::MUTED };
        let mut text_ui = ui.new_child(egui::UiBuilder::new().max_rect(text_rect).layout(egui::Layout::top_down(egui::Align::LEFT)));
        text_ui.spacing_mut().item_spacing.y = 1.0;
        let full_tip = |ui: &mut egui::Ui| {
            if let Some(t) = self.list_track(source, i) {
                ui.set_max_width(ui.spacing().tooltip_width);
                ui.label(track_caption(&t.artist, &t.title));
            }
        };
        text_ui.add(egui::Label::new(egui::RichText::new(title_text).font(theme::semibold_font(14.0)).color(title_color)).selectable(false).truncate())
            .on_hover_ui(full_tip);
        text_ui.add(egui::Label::new(egui::RichText::new(artist_text).size(13.0).color(artist_color)).selectable(false).truncate())
            .on_hover_ui(full_tip);

        let mut duration_ui = ui.new_child(egui::UiBuilder::new().max_rect(duration_rect).layout(egui::Layout::right_to_left(egui::Align::Center)));
        duration_ui.set_min_height(card_rect.height());
        let time_color = if !playable { dim } else if is_playing { theme::PLAYING } else { theme::MUTED };
        duration_ui.add(egui::Label::new(egui::RichText::new(dur).font(theme::mono_font(12.0)).color(time_color)).selectable(false));

        let mut action_ui = ui.new_child(egui::UiBuilder::new().max_rect(action_rect).layout(egui::Layout::right_to_left(egui::Align::Center)));
        action_ui.set_min_height(card_rect.height());
        let action_clicked = self.render_track_action(&mut action_ui, source, i, &tid, &resp, pointer_over_row || delete_confirm);
        if !action_clicked && resp.clicked() {
            self.selected_index = Some(i);
            if playable {
                self.play_from_list(source, i);
            }
        }
        let is_current = self.now_playing.as_ref().and_then(|np| np.track_id) == Some(tid);
        if !playable {
            resp.clone().on_hover_text(UNAVAILABLE_TOOLTIP);
        }
        resp.context_menu(|ui| {
            let caption = self.list_track(source, i).map(|t| track_caption(&t.artist, &t.title)).unwrap_or_default();
            self.track_menu(ui, tid, caption, is_current);
        });
    }

    fn track_menu(&mut self, ui: &mut egui::Ui, tid: TrackId, caption: String, is_current: bool) {
        if ui.button(SIMILAR_TRACKS_MENU).clicked() {
            self.open_similar_tracks(tid, caption.clone());
            ui.close();
        }
        if ui.button(COPY_TITLE_MENU).clicked() {
            ui.ctx().copy_text(caption);
            self.set_transient_status(TITLE_COPIED_TEXT, 2);
            ui.close();
        }
        if is_current && ui.button(SAVE_MP3_MENU).clicked() {
            self.save_current_track();
            ui.close();
        }
    }

    fn render_track_action(&mut self, ui: &mut egui::Ui, source: QueueSource, i: usize, tid: &TrackId, row_resp: &egui::Response, visible: bool) -> bool {
        match source {
            QueueSource::MyMusic => self.render_delete_action(ui, i, tid, row_resp, visible),
            QueueSource::Playlist | QueueSource::Search | QueueSource::Recommendations | QueueSource::Recent => self.render_add_action(ui, source, i, tid, visible),
        }
    }

    fn render_add_action(&mut self, ui: &mut egui::Ui, source: QueueSource, i: usize, tid: &TrackId, visible: bool) -> bool {
        let mine = match self.list_track(source, i) {
            Some(track) => self.track_is_mine(track),
            None => true,
        };
        if !visible || mine { return false; }
        let state = self.add_states.get(tid).cloned().unwrap_or(AddState::Idle);
        match state {
            AddState::Running => {
                ui.add(egui::Label::new(egui::RichText::new("...").font(theme::mono_font(12.0)).color(theme::MUTED)).selectable(false));
                false
            }
            AddState::Done => {
                let (rect, _) = ui.allocate_exact_size(egui::vec2(24.0, 24.0), egui::Sense::hover());
                let c = rect.center();
                let stroke = egui::Stroke::new(1.5, theme::ACCENT);
                ui.painter().line_segment([c + egui::vec2(-5.0, 0.0), c + egui::vec2(-1.5, 3.5)], stroke);
                ui.painter().line_segment([c + egui::vec2(-1.5, 3.5), c + egui::vec2(5.0, -3.5)], stroke);
                false
            }
            AddState::Idle => {
                let (rect, resp) = ui.allocate_exact_size(egui::vec2(24.0, 24.0), egui::Sense::click());
                let color = if resp.hovered() { theme::ACCENT } else { theme::MUTED };
                if resp.hovered() {
                    ui.painter().rect_filled(rect, egui::CornerRadius::same(6), theme::HOVER);
                }
                let center = rect.center();
                let r = 5.5;
                ui.painter().line_segment([center - egui::vec2(r, 0.0), center + egui::vec2(r, 0.0)], egui::Stroke::new(1.5, color));
                ui.painter().line_segment([center - egui::vec2(0.0, r), center + egui::vec2(0.0, r)], egui::Stroke::new(1.5, color));
                let resp = resp.on_hover_text(ADD_TRACK_TOOLTIP);
                if resp.clicked() {
                    if let Some(track) = self.list_track(source, i).cloned() {
                        self.start_add_track(track);
                    }
                    return true;
                }
                false
            }
            AddState::Error(msg) => {
                let (rect, resp) = ui.allocate_exact_size(egui::vec2(24.0, 24.0), egui::Sense::click());
                let color = if resp.hovered() { theme::ACCENT } else { theme::MUTED };
                if resp.hovered() {
                    ui.painter().rect_filled(rect, egui::CornerRadius::same(6), theme::HOVER);
                }
                let center = rect.center();
                let r = 5.5;
                ui.painter().line_segment([center - egui::vec2(r, 0.0), center + egui::vec2(r, 0.0)], egui::Stroke::new(1.5, color));
                ui.painter().line_segment([center - egui::vec2(0.0, r), center + egui::vec2(0.0, r)], egui::Stroke::new(1.5, color));
                let resp = resp.on_hover_text(format!("{}\n{}", ADD_TRACK_TOOLTIP, msg));
                if resp.clicked() {
                    if let Some(track) = self.list_track(source, i).cloned() {
                        self.start_add_track(track);
                    }
                    return true;
                }
                false
            }
        }
    }

    fn render_delete_action(&mut self, ui: &mut egui::Ui, i: usize, tid: &TrackId, row_resp: &egui::Response, visible: bool) -> bool {
        let state = self.delete_states.get(tid).cloned().unwrap_or(DeleteState::Idle);
        match state {
            DeleteState::Idle => {
                if !visible { return false; }
                let (rect, resp) = ui.allocate_exact_size(egui::vec2(24.0, 24.0), egui::Sense::click());
                let color = if resp.hovered() { theme::WARN } else { theme::MUTED };
                if resp.hovered() {
                    ui.painter().rect_filled(rect, egui::CornerRadius::same(6), theme::HOVER);
                }
                let center = rect.center();
                let r = 5.5;
                ui.painter().line_segment([center - egui::vec2(r, r), center + egui::vec2(r, r)], egui::Stroke::new(1.5, color));
                ui.painter().line_segment([center + egui::vec2(-r, r), center + egui::vec2(r, -r)], egui::Stroke::new(1.5, color));
                let resp = resp.on_hover_text(REMOVE_TRACK_TOOLTIP);
                if resp.clicked() {
                    self.delete_states.insert(*tid, DeleteState::Confirm);
                    return true;
                }
                false
            }
            DeleteState::Running => {
                if visible {
                    ui.add(egui::Label::new(egui::RichText::new("...").font(theme::mono_font(12.0)).color(theme::MUTED)).selectable(false));
                }
                false
            }
            DeleteState::Confirm => {
                let mut clicked_any = false;
                let (yes_rect, _) = ui.allocate_exact_size(egui::vec2(42.0, 24.0), egui::Sense::hover());
                let yes = confirm_pill_button(ui, yes_rect, &format!("delete.yes.{i}"), "\u{0414}\u{0430}", true);
                let (no_rect, _) = ui.allocate_exact_size(egui::vec2(48.0, 24.0), egui::Sense::hover());
                let no = confirm_pill_button(ui, no_rect, &format!("delete.no.{i}"), "\u{041D}\u{0435}\u{0442}", false);
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(format!("{}?", REMOVE_TRACK_TOOLTIP))
                            .font(theme::semibold_font(12.5))
                            .color(theme::MUTED),
                    )
                    .selectable(false),
                );
                if yes {
                    clicked_any = true;
                    if let Some(track) = self.tracks.get(i).cloned() {
                        self.start_delete_track(track);
                    }
                }
                if no {
                    clicked_any = true;
                    self.delete_states.insert(*tid, DeleteState::Idle);
                }
                if !clicked_any
                    && row_resp.clicked()
                    && !ui.rect_contains_pointer(yes_rect)
                    && !ui.rect_contains_pointer(no_rect)
                {
                    self.delete_states.insert(*tid, DeleteState::Idle);
                }
                clicked_any
            }
        }
    }

    fn start_add_track(&mut self, track: Track) {
        let tid = TrackId::from_track(&track);
        self.add_states.insert(tid, AddState::Running);
        let token = self.token.clone();
        let ua = self.ua.clone();
        let tx = self.ui_evt_tx.clone();
        let ctx = self.egui_ctx.clone();
        std::thread::spawn(move || {
            let res = (|| -> anyhow::Result<()> {
                let client = api::build_client(&ua)?;
                let owner_s = track.owner_id.to_string();
                let audio_s = track.id.to_string();
                let mut params: Vec<(&str, &str)> = vec![("owner_id", owner_s.as_str()), ("audio_id", audio_s.as_str())];
                let ak = track.access_key.clone();
                if let Some(ak) = ak.as_deref() {
                    params.push(("access_key", ak));
                }
                let result: serde_json::Value = api::vk_call(&client, &token, "audio.add", &params)?;
                // VK may return audio_id or 0/response; treat any non-error as success
                let _ = result;
                Ok(())
            })();
            match res {
                Ok(()) => { let _ = tx.send(UiEvent::AddDone { track_id: tid }); }
                Err(e) => {
                    let auth = api::is_auth_error(&e);
                    let msg = api::sanitize_output(&format!("{e:#}"));
                    if msg.contains("already") || msg.contains("Audio already added") || msg.contains("already added") {
                        let _ = tx.send(UiEvent::AddDone { track_id: tid });
                    } else {
                        let _ = tx.send(UiEvent::AddError { track_id: tid, msg, auth });
                    }
                }
            }
            ctx.request_repaint();
        });
    }

    fn start_delete_track(&mut self, track: Track) {
        let tid = TrackId::from_track(&track);
        self.delete_states.insert(tid, DeleteState::Running);
        let token = self.token.clone();
        let ua = self.ua.clone();
        let tx = self.ui_evt_tx.clone();
        let ctx = self.egui_ctx.clone();
        std::thread::spawn(move || {
            let res = (|| -> anyhow::Result<()> {
                let client = api::build_client(&ua)?;
                let owner_s = track.owner_id.to_string();
                let audio_s = track.id.to_string();
                let params: Vec<(&str, &str)> = vec![("owner_id", owner_s.as_str()), ("audio_id", audio_s.as_str())];
                let _: serde_json::Value = api::vk_call(&client, &token, "audio.delete", &params)?;
                Ok(())
            })();
            match res {
                Ok(()) => { let _ = tx.send(UiEvent::DeleteDone { track_id: tid }); }
                Err(e) => {
                    let auth = api::is_auth_error(&e);
                    let msg = api::sanitize_output(&format!("{e:#}"));
                    let _ = tx.send(UiEvent::DeleteError { track_id: tid, msg, auth });
                }
            }
            ctx.request_repaint();
        });
    }

}

fn save_directory() -> Option<PathBuf> {
    let profile = std::env::var_os("USERPROFILE")?;
    let profile = PathBuf::from(profile);
    let music = profile.join("Music");
    if music.is_dir() {
        return Some(music);
    }
    let downloads = profile.join("Downloads");
    if downloads.is_dir() {
        return Some(downloads);
    }
    None
}

fn sanitize_file_name(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        if ch.is_control() || matches!(ch, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') {
            out.push(' ');
        } else {
            out.push(ch);
        }
    }
    let cleaned = out.trim().trim_matches('.').trim();
    let mut name = if cleaned.is_empty() { "track".to_string() } else { cleaned.to_string() };
    if name.chars().count() > 120 {
        name = name.chars().take(120).collect::<String>();
        name = name.trim_end().to_string();
    }
    name
}

fn unique_save_path(dir: &Path, stem: &str) -> PathBuf {
    let mut path = dir.join(format!("{stem}.mp3"));
    let mut n = 2u32;
    while path.exists() {
        path = dir.join(format!("{stem} ({n}).mp3"));
        n += 1;
    }
    path
}

impl eframe::App for GuiAppImpl {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.fps_enabled {
            self.fps_logic += 1;
        }
        self.handle_events(ctx);
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let pass_index = ctx.current_pass_index();
        if pass_index == 0 {
            let elapsed = self.last_frame.elapsed();
            if elapsed < Duration::from_millis(16) {
                std::thread::sleep(Duration::from_millis(16) - elapsed);
            }
            self.last_frame = Instant::now();
        }
        self.handle_keyboard(&ctx);
        if self.fps_enabled {
            self.fps_passes += 1;
            if pass_index == 0 { self.fps_frames += 1; }
            let elapsed = self.fps_last.elapsed();
            if elapsed >= Duration::from_secs(10) {
                let logic_only = self.fps_logic.saturating_sub(self.fps_frames);
                crate::log_fps_line(&format!("passes: {}, frames: {}, logic: {}", self.fps_passes, self.fps_frames, logic_only));
                self.fps_passes = 0; self.fps_frames = 0; self.fps_logic = 0; self.fps_last = Instant::now();
            }
        }

        let panel_frame = egui::Frame::new()
            .fill(theme::DECK)
            .stroke(egui::Stroke::NONE)
            .inner_margin(egui::Margin {
                left: PANEL_MARGIN_X as i8,
                right: PANEL_MARGIN_X as i8,
                top: 0,
                bottom: 0,
            });
        egui::Panel::bottom("bottom")
            .frame(panel_frame)
            .show_separator_line(false)
            .min_size(PANEL_HEIGHT)
            .max_size(PANEL_HEIGHT)
            .default_size(PANEL_HEIGHT)
            .show(ui, |ui| {
                let content = ui.available_rect_before_wrap();
                let top_y = content.min.y;
                let full_bar = egui::Rect::from_min_max(
                    egui::pos2(content.min.x - PANEL_MARGIN_X, top_y),
                    egui::pos2(content.max.x + PANEL_MARGIN_X, content.max.y),
                );
                let cover_dom = self.current_cover_medium()
                    .and_then(|url| self.cover_cache.dominant_color(url));
                let p = ui.painter();
                p.line_segment(
                    [
                        egui::pos2(full_bar.min.x, top_y + 0.5),
                        egui::pos2(full_bar.max.x, top_y + 0.5),
                    ],
                    egui::Stroke::new(1.0, theme::BORDER),
                );

                let has_duration = self.now_playing.as_ref()
                    .and_then(|np| np.duration_secs)
                    .filter(|&d| d > 0)
                    .is_some();
                let pos = self.now_playing.as_ref().map(|np| np.position_secs()).unwrap_or(0);
                let dur = self.now_playing.as_ref().and_then(|np| np.duration_secs).unwrap_or(pos.max(1));
                let shown_pos = self.seek_drag.unwrap_or(pos).min(dur.max(1));
                let fraction = if has_duration { shown_pos as f32 / dur.max(1) as f32 } else { 0.0 };
                let layout = player_layout(content);
                let (cx, btn_cy) = (layout.buttons.x, layout.buttons.y);
                let progress_rect = layout.seek;
                let progress_y = progress_rect.center().y;
                let speaker_rect = layout.speaker;
                let vol_bar_rect = layout.volume;
                let volume_cy = vol_bar_rect.center().y;
                let time_font = theme::mono_font(12.5);
                let pct_font = theme::mono_font(11.5);
                let seek_resp = ui.interact(progress_rect, ui.make_persistent_id("bottom.seek"), egui::Sense::click_and_drag());
                let seek_active = has_duration && (seek_resp.hovered() || seek_resp.dragged());
                let seek_fill = if let Some([r, g, b]) = cover_dom {
                    egui::Color32::from_rgb(r, g, b).lerp_to_gamma(theme::PLAYING, 0.8)
                } else {
                    theme::PLAYING
                };
                paint_bar(
                    ui.painter(),
                    egui::Rect::from_center_size(progress_rect.center(), egui::vec2(progress_rect.width(), 4.0)),
                    fraction,
                    seek_fill,
                    seek_active,
                );
                if seek_active {
                    seek_resp.clone().on_hover_cursor(egui::CursorIcon::PointingHand);
                }
                if has_duration
                    && let Some(pointer) = seek_resp.interact_pointer_pos().or_else(|| seek_resp.hover_pos()) {
                        let t = ((pointer.x - progress_rect.min.x) / progress_rect.width()).clamp(0.0, 1.0);
                        let text = api::format_mm_ss((t * dur.max(1) as f32) as u64);
                        let tip_w = measure_label_width(ui, &text, theme::mono_font(11.0)) + 12.0;
                        let tip_x = pointer.x.clamp(progress_rect.min.x + tip_w * 0.5, progress_rect.max.x - tip_w * 0.5);
                        let tp = ui.ctx().layer_painter(egui::LayerId::new(
                            egui::Order::Tooltip,
                            egui::Id::unique("bottom.seek.tip"),
                        ));
                        let tip_rect = egui::Rect::from_center_size(
                            egui::pos2(tip_x, progress_y - 18.0),
                            egui::vec2(tip_w, 20.0),
                        );
                        tp.rect_filled(tip_rect, egui::CornerRadius::same(6), theme::SURFACE_HIGH);
                        tp.rect_stroke(
                            tip_rect,
                            egui::CornerRadius::same(6),
                            egui::Stroke::new(1.0, theme::HAIRLINE),
                            egui::StrokeKind::Inside,
                        );
                        tp.text(
                            tip_rect.center(),
                            egui::Align2::CENTER_CENTER,
                            text,
                            theme::mono_font(11.0),
                            theme::TEXT,
                        );
                    }
                let seek_clicked = has_duration && seek_resp.clicked();
                let seek_dragged = has_duration && seek_resp.dragged();
                if (seek_clicked || seek_dragged)
                    && let Some(pointer) = seek_resp.interact_pointer_pos() {
                        let t = ((pointer.x - progress_rect.min.x) / progress_rect.width()).clamp(0.0, 1.0);
                        self.seek_drag = Some((t * dur.max(1) as f32) as u64);
                    }
                let commit_seek = seek_clicked || (has_duration && seek_resp.drag_stopped());
                if commit_seek {
                    let target = self.seek_drag.unwrap_or(pos).min(dur);
                    self.commit_seek(target);
                }

                let (title, artist, active) = if let Some(np) = &self.now_playing {
                    (np.title.clone(), np.artist.clone(), true)
                } else if let Some(t) = &self.restored_track {
                    (t.title.clone(), t.artist.clone(), false)
                } else {
                    (NOTHING_PLAYING_TEXT.to_string(), String::new(), false)
                };
                self.ensure_cjk_font(ui.ctx(), &title);
                self.ensure_cjk_font(ui.ctx(), &artist);
                let cover_rect = layout.cover;
                let text_rect = layout.text;
                let current_cover = self.current_cover_medium().map(str::to_owned);
                self.paint_cover(ui, cover_rect, current_cover.as_deref());
                let mut left_ui = ui.new_child(egui::UiBuilder::new().max_rect(text_rect).layout(egui::Layout::top_down(egui::Align::LEFT)));
                left_ui.spacing_mut().item_spacing.y = 2.0;
                let has_track = self.now_playing.as_ref().map(|np| np.track_id.is_some()).unwrap_or(false);
                if has_track {
                    let jump_rect = egui::Rect::from_min_max(
                        cover_rect.min,
                        egui::pos2(text_rect.max.x, cover_rect.max.y.min(btn_cy - 16.0)),
                    );
                    let jump_resp = ui.interact(jump_rect, ui.make_persistent_id("bottom.jump"), egui::Sense::click());
                    let jump_resp = jump_resp.on_hover_text(JUMP_TO_CURRENT_TOOLTIP);
                    if jump_resp.hovered() {
                        jump_resp.clone().on_hover_cursor(egui::CursorIcon::PointingHand);
                    }
                    if jump_resp.clicked() {
                        self.jump_to_current_track();
                    }
                    jump_resp.context_menu(|ui| {
                        let current = self.now_playing.as_ref()
                            .and_then(|np| np.track_id.map(|tid| (tid, track_caption(&np.artist, &np.title))));
                        if let Some((tid, caption)) = current {
                            self.track_menu(ui, tid, caption, true);
                        }
                    });
                }
                let full_tip = track_caption(&artist, &title);
                if !title.is_empty() {
                    left_ui.add(
                        egui::Label::new(
                            egui::RichText::new(title)
                                .font(theme::semibold_font(16.0))
                                .color(if active { theme::TEXT } else { theme::MUTED }),
                        )
                        .selectable(false)
                        .truncate(),
                    ).on_hover_text(full_tip.clone());
                }
                if !artist.is_empty() {
                    left_ui.add(
                        egui::Label::new(egui::RichText::new(artist).size(13.0).color(theme::MUTED))
                            .selectable(false)
                            .truncate(),
                    ).on_hover_text(full_tip);
                }

                let paused = self.now_playing.as_ref().map(|np| np.paused).unwrap_or(false);
                let play_icon = if paused || self.now_playing.is_none() { TransportIcon::Play } else { TransportIcon::Pause };
                let play_tooltip = if matches!(play_icon, TransportIcon::Play) { PLAY_TOOLTIP } else { PAUSE_TOOLTIP };
                let play_enabled = self.now_playing.is_some() || self.restored_track.is_some();
                let side_enabled = self.now_playing.is_some();
                let shuffle_rect = egui::Rect::from_center_size(egui::pos2(cx - 98.0, btn_cy), egui::vec2(28.0, 28.0));
                let prev_rect = egui::Rect::from_center_size(egui::pos2(cx - 54.0, btn_cy), egui::vec2(32.0, 32.0));
                let play_rect = egui::Rect::from_center_size(egui::pos2(cx, btn_cy), egui::vec2(42.0, 42.0));
                let next_rect = egui::Rect::from_center_size(egui::pos2(cx + 54.0, btn_cy), egui::vec2(32.0, 32.0));
                let repeat_rect = egui::Rect::from_center_size(egui::pos2(cx + 98.0, btn_cy), egui::vec2(28.0, 28.0));
                let shuffle_tip = if self.shuffle { SHUFFLE_ON_TOOLTIP } else { SHUFFLE_OFF_TOOLTIP };
                if mode_button(ui, shuffle_rect, "bottom.shuffle", ModeIcon::Shuffle, self.shuffle, shuffle_tip) {
                    self.toggle_shuffle();
                }
                if transport_button(ui, prev_rect, "bottom.prev", TransportIcon::Prev, side_enabled, PREV_TOOLTIP) {
                    self.play_prev();
                }
                if transport_button(ui, play_rect, "bottom.play", play_icon, play_enabled, play_tooltip) {
                    self.toggle_play_pause();
                }
                if transport_button(ui, next_rect, "bottom.next", TransportIcon::Next, side_enabled, NEXT_TOOLTIP) {
                    self.play_next();
                }
                let repeat_active = self.repeat_mode != RepeatMode::Off;
                let repeat_icon = if self.repeat_mode == RepeatMode::One { ModeIcon::RepeatOne } else { ModeIcon::Repeat };
                let repeat_tip = match self.repeat_mode {
                    RepeatMode::Off => REPEAT_OFF_TOOLTIP,
                    RepeatMode::All => REPEAT_ALL_TOOLTIP,
                    RepeatMode::One => REPEAT_ONE_TOOLTIP,
                };
                if mode_button(ui, repeat_rect, "bottom.repeat", repeat_icon, repeat_active, repeat_tip) {
                    self.repeat_mode = self.repeat_mode.next();
                    storage::save_repeat(self.repeat_mode.as_str());
                }
                if self.shuffle {
                    ui.painter().circle_filled(egui::pos2(shuffle_rect.center().x, shuffle_rect.max.y - 1.0), 1.6, theme::ACCENT);
                }
                if repeat_active {
                    ui.painter().circle_filled(egui::pos2(repeat_rect.center().x, repeat_rect.max.y - 1.0), 1.6, theme::ACCENT);
                }

                let dur_text = if has_duration { api::format_mm_ss(dur) } else { "--:--".to_string() };
                let cur_text = api::format_mm_ss(shown_pos);
                let tp = ui.painter();
                tp.text(
                    egui::pos2(progress_rect.min.x - 10.0, progress_y),
                    egui::Align2::RIGHT_CENTER,
                    cur_text,
                    time_font.clone(),
                    theme::TEXT_SOFT,
                );
                tp.text(
                    egui::pos2(progress_rect.max.x + 10.0, progress_y),
                    egui::Align2::LEFT_CENTER,
                    dur_text,
                    time_font,
                    theme::MUTED,
                );

                let muted = self.volume <= 0.0;
                draw_speaker(ui.painter(), speaker_rect.center(), muted);
                let speaker_resp = ui.interact(speaker_rect, ui.make_persistent_id("bottom.mute"), egui::Sense::click())
                    .on_hover_text(if muted { UNMUTE_TOOLTIP } else { MUTE_TOOLTIP });
                if speaker_resp.hovered() {
                    speaker_resp.clone().on_hover_cursor(egui::CursorIcon::PointingHand);
                }
                if speaker_resp.clicked() {
                    self.toggle_mute();
                }

                let vol_resp = ui.interact(vol_bar_rect, ui.make_persistent_id("bottom.volume"), egui::Sense::click_and_drag());
                let vol_active = vol_resp.hovered() || vol_resp.dragged();
                paint_bar(
                    ui.painter(),
                    egui::Rect::from_center_size(vol_bar_rect.center(), egui::vec2(vol_bar_rect.width(), 4.0)),
                    self.volume,
                    if vol_active { theme::ACCENT_HOVER } else { theme::ACCENT },
                    vol_active,
                );
                if vol_active {
                    vol_resp.clone().on_hover_cursor(egui::CursorIcon::PointingHand);
                }
                if (vol_resp.clicked() || vol_resp.dragged())
                    && let Some(pointer) = vol_resp.interact_pointer_pos() {
                        let t = ((pointer.x - vol_bar_rect.min.x) / vol_bar_rect.width()).clamp(0.0, 1.0);
                        self.volume = t.clamp(0.0, 1.0);
                        self.volume_before_mute = None;
                        let _ = self.cmd_tx.send(PlayerCmd::SetVolume(self.volume));
                    }
                if vol_resp.drag_stopped() || vol_resp.clicked() {
                    storage::save_volume(self.volume);
                }
                let pct = (self.volume * 100.0).round().clamp(0.0, 100.0) as i32;
                ui.painter().text(
                    egui::pos2(content.max.x, volume_cy),
                    egui::Align2::RIGHT_CENTER,
                    format!("{pct}%"),
                    pct_font,
                    theme::MUTED,
                );

                let status = friendly_status(if self.status.is_empty() { &self.hotkey_status } else { &self.status });
                if !status.is_empty() {
                    self.ensure_cjk_font(ui.ctx(), &status);
                    let is_err = status_is_error(&status);
                    let font = egui::FontId::proportional(11.5);
                    let max_w = (content.width() - 32.0).max(120.0);
                    let text_w = measure_label_width(ui, &status, font.clone()).min(max_w - 24.0);
                    let toast_rect = egui::Rect::from_center_size(
                        egui::pos2(content.center().x, top_y - 16.0),
                        egui::vec2(text_w + 26.0, 26.0),
                    );
                    let tp = ui.ctx().layer_painter(egui::LayerId::new(
                        egui::Order::Foreground,
                        egui::Id::unique("bottom.status.toast"),
                    ));
                    tp.rect_filled(
                        toast_rect,
                        egui::CornerRadius::same(theme::RADIUS_MD),
                        theme::SURFACE_HIGH,
                    );
                    tp.rect_stroke(
                        toast_rect,
                        egui::CornerRadius::same(theme::RADIUS_MD),
                        egui::Stroke::new(
                            1.0,
                            if is_err { theme::WARN } else { theme::accent_alpha(85) },
                        ),
                        egui::StrokeKind::Inside,
                    );
                    let text_color = if is_err { theme::WARN } else { theme::TEXT_SOFT };
                    let galley = tp.layout(status, font, text_color, text_w + 4.0);
                    tp.galley(
                        egui::pos2(
                            toast_rect.center().x - galley.size().x * 0.5,
                            toast_rect.center().y - galley.size().y * 0.5,
                        ),
                        galley,
                        text_color,
                    );
                }
            });

        egui::CentralPanel::default().show(ui, |ui| {
            if !self.logged_in {
                self.login_ui(ui);
                return;
            }

            self.ensure_my_user_id();

            let (top_rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), TOP_BAR_H), egui::Sense::hover());
            ui.painter().rect_filled(top_rect, egui::CornerRadius::same(0), theme::PANEL);
            ui.painter().line_segment(
                [egui::pos2(top_rect.min.x, top_rect.max.y), egui::pos2(top_rect.max.x, top_rect.max.y)],
                egui::Stroke::new(1.0, theme::BORDER),
            );
            let mut tab_x = top_rect.min.x + 4.0;

            let tab_font = theme::semibold_font(13.0);
            let tab_y = top_rect.min.y + 6.0;
            let tab_h = TOP_BAR_H - 12.0;
            let labels = [
                TAB_MY_MUSIC_LABEL,
                TAB_PLAYLISTS_LABEL,
                TAB_SEARCH_LABEL,
                TAB_RECOMMENDATIONS_LABEL,
                TAB_RECENT_LABEL,
            ];
            let tabs = [Tab::MyMusic, Tab::Playlists, Tab::Search, Tab::Recommendations, Tab::Recent];
            let tab_widths = *self.tab_widths.get_or_insert_with(|| {
                std::array::from_fn(|i| measure_label_width(ui, labels[i], tab_font.clone()) + 18.0)
            });
            for ((label, tab), w) in labels.iter().zip(tabs.iter()).zip(tab_widths) {
                let rect = egui::Rect::from_min_size(egui::pos2(tab_x, tab_y), egui::vec2(w, tab_h));
                if text_tab(ui, rect, label, label, tab_font.clone(), self.active_tab == *tab) {
                    self.selected_index = selection_after_switch(self.active_tab, *tab, self.selected_index);
                    self.active_tab = *tab;
                    if *tab == Tab::Recent { self.request_recent_resolve(); }
                }
                tab_x += w + TOP_TAB_GAP;
            }

            let mut logout_clicked = false;
            let mut check_updates_clicked = false;
            let mut release_page_clicked = false;
            let menu_center_x = top_rect.max.x - 20.0;
            let pill_right = menu_center_x - TOP_MENU_SIZE * 0.5 - 10.0;
            let update_label = if self.update_downloading {
                Some(UPDATE_DOWNLOADING_TEXT.to_string())
            } else {
                self.update_info.as_ref().map(|info| format!("{}{}", UPDATE_PILL_PREFIX, info.version))
            };
            let mut update_clicked = false;
            if let Some(label) = update_label {
                let pill_font = theme::semibold_font(11.0);
                let pill_w = measure_label_width(ui, &label, pill_font) + 20.0;
                let pill_center_x = pill_right - pill_w * 0.5;
                let pill_rect = egui::Rect::from_center_size(
                    egui::pos2(pill_center_x, top_rect.center().y),
                    egui::vec2(pill_w, 22.0),
                );
                update_clicked = primary_pill_button(ui, pill_rect, "top.update", &label) && !self.update_downloading;
            }
            let menu_rect = egui::Rect::from_center_size(
                egui::pos2(menu_center_x, top_rect.center().y),
                egui::vec2(TOP_MENU_SIZE, TOP_MENU_SIZE),
            );
            let menu_resp = ui.interact(menu_rect, ui.make_persistent_id("top.menu"), egui::Sense::click());
            if menu_resp.hovered() {
                ui.painter().rect_filled(menu_rect.shrink(1.0), egui::CornerRadius::same(8), theme::HOVER);
            }
            draw_menu_dots(ui.painter(), menu_rect.center(), menu_resp.hovered());
            let menu_resp = menu_resp.on_hover_text(MENU_TOOLTIP);
            if menu_resp.hovered() {
                menu_resp.clone().on_hover_cursor(egui::CursorIcon::PointingHand);
            }
            egui::Popup::menu(&menu_resp)
                .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
                .show(|ui| {
                    if ui.button(UPDATE_CHECK_LABEL).clicked() {
                        ui.close();
                        check_updates_clicked = true;
                    }
                    if self.update_failed && ui.button(UPDATE_RELEASE_LABEL).clicked() {
                        ui.close();
                        release_page_clicked = true;
                    }
                    if ui.button(LOGOUT_LABEL).clicked() {
                        ui.close();
                        logout_clicked = true;
                    }
                });
            if check_updates_clicked {
                self.spawn_update_check(true);
            }
            if update_clicked {
                self.start_update_download();
            }
            if release_page_clicked {
                let url = self.update_info.as_ref().map(|info| info.release_url.clone()).unwrap_or_else(|| updater::RELEASES_URL.to_string());
                if let Err(msg) = updater::open_release_page(&url) {
                    let safe = api::sanitize_output(&msg);
                    crate::log_status_error(&format!("update release page: {safe}"));
                }
            }
            if logout_clicked {
                self.logout_to_login(None);
            }

            let row_h = TRACK_ROW_HEIGHT;
            ui.spacing_mut().item_spacing.y = LIST_ROW_GAP;
            self.resolve_pending_jump();
            match self.active_tab {
                Tab::MyMusic => {
                    let my_status_error = status_is_error(&self.my_status);
                    let my_status = self.my_status.clone();
                    if !my_status.is_empty() && (!my_status_error || !self.tracks.is_empty()) && self.status_line(ui, &my_status, my_status_error) {
                        self.filter_autoload_stopped = false;
                        self.my_status.clear();
                    }
                    ui.add_space(6.0);
                    let filter_before = self.my_filter.clone();
                    let mut filter_rect = egui::Rect::NOTHING;
                    ui.horizontal(|ui| {
                        ui.add_space(LIST_SIDE_INSET);
                        let field_w = (ui.available_width() - 120.0).max(160.0);
                        let (rect, _) = ui.allocate_exact_size(egui::vec2(field_w, 34.0), egui::Sense::hover());
                        filter_rect = rect;
                        let resp = styled_search_field(ui, rect, &mut self.my_filter, ui.scope_id().with("vkmusic.filter"), FILTER_HINT);
                        if std::mem::take(&mut self.focus_field) { resp.request_focus(); }
                    });
                    ui.add_space(4.0);
                    if self.my_filter != filter_before {
                        self.filter_autoload_stopped = false;
                        self.my_status.clear();
                        self.sync_shuffle_queue();
                    }
                    let filter_active = !self.my_filter.trim().is_empty();
                    self.refresh_my_filter_cache();
                    let total = if filter_active { self.my_filter_cache.len() } else { self.tracks_count.unwrap_or(self.tracks.len() as u64) as usize };
                    let count_text = format!("{} {}", total, tracks_word(total as u64));
                    let count_w = measure_label_width(ui, &count_text, egui::FontId::proportional(12.0));
                    let count_rect = egui::Rect::from_min_size(
                        egui::pos2(ui.available_rect_before_wrap().max.x - LIST_SIDE_INSET - count_w, filter_rect.center().y - 14.0),
                        egui::vec2(count_w + 2.0, 28.0),
                    );
                    let mut count_ui = ui.new_child(egui::UiBuilder::new().max_rect(count_rect).layout(egui::Layout::left_to_right(egui::Align::Center)));
                    count_ui.set_min_height(28.0);
                    count_ui.add(egui::Label::new(egui::RichText::new(count_text).font(egui::FontId::proportional(12.0)).color(theme::MUTED)).selectable(false));
                    let playing_tid = self.now_playing.as_ref().and_then(|np| np.track_id);
                    let list_rect = ui.available_rect_before_wrap();
                    let first_page = self.tracks.is_empty() && (self.loading_tracks || self.tracks_count.is_none());
                    let filter_no_matches = filter_active && self.my_filter_cache.is_empty();
                    let library_empty = !filter_active && self.tracks.is_empty();
                    if my_status_error && self.tracks.is_empty() && !filter_active {
                        if draw_error_state(ui, list_rect, "my.retry", ERR_MY_MUSIC_MAIN, ERR_MY_MUSIC_SUB) {
                            self.filter_autoload_stopped = false;
                            self.my_status.clear();
                            self.request_tracks_load();
                        }
                    } else if filter_no_matches && !self.loading_tracks && !my_status_error {
                        draw_empty_state(ui, list_rect, EmptyIcon::Search, EMPTY_FILTER_MAIN, Some(EMPTY_FILTER_SUB));
                    } else if first_page && !my_status_error {
                        if !filter_active && !self.loading_tracks && total > self.tracks.len() { self.request_tracks_load(); }
                        draw_skeleton_rows(ui, list_rect, row_h);
                    } else if library_empty && !self.loading_tracks && !my_status_error {
                        draw_empty_state(ui, list_rect, EmptyIcon::Music, EMPTY_MY_MUSIC_MAIN, Some(EMPTY_MY_MUSIC_SUB));
                    } else {
                        let scroll = self.track_list_scroll(ui, row_h);
                        scroll.show_rows(ui, row_h, total, |ui, range| {
                            let width = ui.available_width();
                            for row in range.clone() {
                                let index = if filter_active { self.my_filter_cache.get(row).copied() } else if row < self.tracks.len() { Some(row) } else { None };
                                let Some(i) = index else {
                                    if !filter_active && !self.loading_tracks { self.request_tracks_load(); }
                                    continue;
                                };
                                let playing_here = playing_tid == self.tracks.get(i).map(TrackId::from_track);
                                self.render_track_row(ui, i, width, row_h, QueueSource::MyMusic, playing_here);
                            }
                            if !filter_active && range.end + 10 >= self.tracks.len() && !self.loading_tracks { self.request_tracks_load(); }
                        });
                    }
                    if !self.tracks.is_empty() && self.loading_tracks {
                        self.status_line(ui, LOADING_MORE_TEXT, false);
                    }
                }
                Tab::Playlists => {
                    if let Some(pidx) = self.selected_playlist {
                        let pl_title = self.playlists.get(pidx).map(|p| p.title.clone()).unwrap_or_default();
                        self.ensure_cjk_font(ui.ctx(), &pl_title);
                        let total = self.playlist_tracks_count.unwrap_or(self.playlist_tracks.len() as u64) as usize;
                        ui.add_space(6.0);
                        let (header, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 60.0), egui::Sense::hover());
                        let header = header.shrink2(egui::vec2(LIST_SIDE_INSET, 0.0));
                        let back_w = measure_label_width(ui, BACK_LABEL, theme::semibold_font(12.5)) + 38.0;
                        let back_rect = egui::Rect::from_min_size(egui::pos2(header.min.x, header.center().y - 15.0), egui::vec2(back_w, 30.0));
                        let cover_rect = egui::Rect::from_min_size(egui::pos2(back_rect.max.x + 12.0, header.min.y + 2.0), egui::vec2(56.0, 56.0));
                        let pl_cover = self.playlists.get(pidx).and_then(|p| p.cover_medium.clone());
                        self.paint_cover(ui, cover_rect, pl_cover.as_deref());
                        let mut text_ui = ui.new_child(
                            egui::UiBuilder::new()
                                .max_rect(header.with_min_x(cover_rect.max.x + 12.0).shrink2(egui::vec2(0.0, 9.0)))
                                .layout(egui::Layout::top_down(egui::Align::LEFT)),
                        );
                        text_ui.add(
                            egui::Label::new(egui::RichText::new(&pl_title).font(theme::semibold_font(16.0)).color(theme::TEXT))
                                .selectable(false)
                                .truncate(),
                        )
                        .on_hover_text(&pl_title);
                        if self.playlist_tracks_count.is_some() || !self.playlist_tracks.is_empty() {
                            text_ui.add(
                                egui::Label::new(
                                    egui::RichText::new(format!("{} {}", total, tracks_word(total as u64))).size(12.0).color(theme::MUTED),
                                )
                                .selectable(false),
                            );
                        }
                        if back_pill_button(ui, back_rect, "playlist.back", BACK_LABEL) {
                            self.selected_playlist = None;
                            self.selected_index = None;
                        }
                        ui.add_space(4.0);
                        if self.selected_playlist.is_some() {
                            let playlist_status_error = status_is_error(&self.playlist_status);
                            let playlist_status = self.playlist_status.clone();
                            if (!playlist_status_error || !self.playlist_tracks.is_empty()) && self.status_line(ui, &playlist_status, playlist_status_error) {
                                self.playlist_status.clear();
                            }
                            let playing_tid = self.now_playing.as_ref().and_then(|np| np.track_id);
                            let list_rect = ui.available_rect_before_wrap();
                            let first_page = self.playlist_tracks.is_empty()
                                && (self.loading_playlist_tracks || self.playlist_tracks_count.is_none());
                            if playlist_status_error && self.playlist_tracks.is_empty() {
                                if draw_error_state(ui, list_rect, "playlist.retry", ERR_PLAYLIST_MAIN, ERR_RETRY_SUB) {
                                    self.loading_playlist_tracks = false;
                                    self.playlist_status.clear();
                                    self.request_playlist_tracks_load();
                                }
                            } else if first_page && !playlist_status_error {
                                draw_skeleton_rows(ui, list_rect, row_h);
                            } else if total == 0 && self.playlist_tracks_count.is_some() && !playlist_status_error {
                                draw_empty_state(ui, list_rect, EmptyIcon::Music, EMPTY_PLAYLIST_TRACKS_MAIN, Some(EMPTY_PLAYLIST_TRACKS_SUB));
                            } else {
                                let scroll = self.track_list_scroll(ui, row_h);
                                scroll.show_rows(ui, row_h, total, |ui, range| {
                                    let width = ui.available_width();
                                    for i in range.clone() {
                                        if i >= self.playlist_tracks.len() {
                                            if !self.loading_playlist_tracks { self.request_playlist_tracks_load(); }
                                            continue;
                                        }
                                        let playing_here = playing_tid == self.playlist_tracks.get(i).map(TrackId::from_track);
                                        self.render_track_row(ui, i, width, row_h, QueueSource::Playlist, playing_here);
                                    }
                                    if range.end + 10 >= self.playlist_tracks.len() && !self.loading_playlist_tracks { self.request_playlist_tracks_load(); }
                                });
                            }
                            if !self.playlist_tracks.is_empty() && self.loading_playlist_tracks {
                                self.status_line(ui, LOADING_MORE_TEXT, false);
                            }
                        }
                    } else {
                        if self.playlists.is_empty() && !self.loading_playlists && self.playlists_count.is_none() {
                            self.request_playlists_load();
                        }
                        let playlists_status_error = status_is_error(&self.playlists_status);
                        let playlists_status = self.playlists_status.clone();
                        let total = self.playlists_count.unwrap_or(self.playlists.len() as u64) as usize;
                        let playlists_error_empty = playlists_status_error && self.playlists.is_empty();
                        if !playlists_error_empty && self.status_line(ui, &playlists_status, playlists_status_error) {
                            self.playlists_status.clear();
                        }
                        if !self.playlists.is_empty() {
                            let count_text = format!("{} {}", total, playlists_word(total as u64));
                            ui.horizontal(|ui| {
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    ui.add_space(LIST_SIDE_INSET);
                                    ui.add(
                                        egui::Label::new(
                                            egui::RichText::new(count_text)
                                                .font(egui::FontId::proportional(12.0))
                                                .color(theme::MUTED),
                                        )
                                        .selectable(false),
                                    );
                                });
                            });
                        }
                        let list_rect = ui.available_rect_before_wrap();
                        let grid_w = ui.available_width() - ui.spacing().scroll.allocated_width() - LIST_SIDE_INSET * 2.0;
                        let (columns, card_w) = playlist_grid(grid_w);
                        let first_page = self.playlists.is_empty()
                            && (self.loading_playlists || self.playlists_count.is_none());
                        if playlists_error_empty {
                            if draw_error_state(ui, list_rect, "playlists.retry", ERR_PLAYLISTS_MAIN, ERR_RETRY_SUB) {
                                self.loading_playlists = false;
                                self.playlists_status.clear();
                                self.request_playlists_load();
                            }
                        } else if first_page && !playlists_status_error {
                            draw_skeleton_grid(ui, list_rect, columns, card_w);
                        } else if self.playlists.is_empty() && !self.loading_playlists && !playlists_status_error {
                            draw_empty_state(ui, list_rect, EmptyIcon::Music, EMPTY_PLAYLISTS_MAIN, Some(EMPTY_PLAYLISTS_SUB));
                        } else {
                            ui.spacing_mut().item_spacing.y = GRID_GAP;
                            let row_height = card_w - GRID_CARD_PAD + GRID_TEXT_H;
                            egui::ScrollArea::vertical().id_salt("playlists.grid").auto_shrink([false, false]).show_rows(ui, row_height, total.div_ceil(columns), |ui, range| {
                                let width = ui.available_width();
                                let last = (range.end * columns).min(total);
                                for row in range {
                                    let (row_rect, _) = ui.allocate_exact_size(egui::vec2(width, row_height), egui::Sense::hover());
                                    for column in 0..columns {
                                        let i = row * columns + column;
                                        if i >= self.playlists.len() { break; }
                                        let card = egui::Rect::from_min_size(
                                            egui::pos2(row_rect.min.x + LIST_SIDE_INSET + column as f32 * (card_w + GRID_GAP), row_rect.min.y),
                                            egui::vec2(card_w, row_height),
                                        );
                                        self.render_playlist_card(ui, i, card);
                                    }
                                }
                                if last + columns >= self.playlists.len() && !self.loading_playlists { self.request_playlists_load(); }
                            });
                        }
                        if !self.playlists.is_empty() && self.loading_playlists {
                            self.status_line(ui, LOADING_MORE_TEXT, false);
                        }
                    }
                }
                Tab::Search => {
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.add_space(LIST_SIDE_INSET);
                        let button_w = 84.0;
                        let field_w = (ui.available_width() - button_w - 12.0).max(160.0);
                        let (field_rect, _) = ui.allocate_exact_size(egui::vec2(field_w, 34.0), egui::Sense::hover());
                        let resp = styled_search_field(ui, field_rect, &mut self.search_input, ui.scope_id().with("vkmusic.search"), SEARCH_HINT);
                        if std::mem::take(&mut self.focus_field) { resp.request_focus(); }
                        let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                        let (button_rect, _) = ui.allocate_exact_size(egui::vec2(button_w, 34.0), egui::Sense::hover());
                        let clicked = primary_pill_button(ui, button_rect, "search.find", FIND_LABEL);
                        if clicked || enter {
                            self.start_search();
                        }
                    });
                    let search_status_error = status_is_error(&self.search_status);
                    let search_status = self.search_status.clone();
                    let total = self.search_count.unwrap_or(self.search_tracks.len() as u64) as usize;
                    let query_empty = self.search_input.trim().is_empty() && self.search_query.trim().is_empty();
                    let search_error_empty = search_status_error && self.search_tracks.is_empty();
                    if !search_error_empty && self.status_line(ui, &search_status, search_status_error) {
                        self.search_status.clear();
                    }
                    if !query_empty && total > 0 && !self.search_tracks.is_empty() && !search_status_error {
                        let found_text = format!("{}{} {}", SEARCH_FOUND_PREFIX, total, tracks_word(total as u64));
                        ui.horizontal(|ui| {
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                ui.add_space(LIST_SIDE_INSET);
                                ui.add(
                                    egui::Label::new(
                                        egui::RichText::new(found_text)
                                            .font(egui::FontId::proportional(12.0))
                                            .color(theme::MUTED),
                                    )
                                    .selectable(false),
                                );
                            });
                        });
                    }
                    let playing_tid = self.now_playing.as_ref().and_then(|np| np.track_id);
                    let list_rect = ui.available_rect_before_wrap();
                    let first_page = !query_empty && self.search_tracks.is_empty()
                        && (self.loading_search || self.search_count.is_none());
                    let no_results = !query_empty && self.search_tracks.is_empty() && !self.loading_search
                        && self.search_count.is_some() && !search_status_error;
                    if search_error_empty {
                        if draw_error_state(ui, list_rect, "search.retry", ERR_SEARCH_MAIN, ERR_RETRY_SUB) {
                            self.loading_search = false;
                            self.search_status.clear();
                            self.request_search_load();
                        }
                    } else if query_empty && self.search_tracks.is_empty() && !self.loading_search && !search_status_error {
                        draw_empty_state(ui, list_rect, EmptyIcon::Search, EMPTY_SEARCH_IDLE_MAIN, Some(EMPTY_SEARCH_IDLE_SUB));
                    } else if first_page && !search_status_error {
                        if !self.loading_search && !self.search_query.trim().is_empty() && total > self.search_tracks.len() { self.request_search_load(); }
                        draw_skeleton_rows(ui, list_rect, row_h);
                    } else if no_results {
                        draw_empty_state(ui, list_rect, EmptyIcon::Search, EMPTY_SEARCH_NONE_MAIN, Some(EMPTY_SEARCH_NONE_SUB));
                    } else {
                        let scroll = self.track_list_scroll(ui, row_h);
                        scroll.show_rows(ui, row_h, total, |ui, range| {
                            let width = ui.available_width();
                            for i in range.clone() {
                                if i >= self.search_tracks.len() {
                                    if !self.loading_search && !self.search_query.trim().is_empty() { self.request_search_load(); }
                                    continue;
                                }
                                let playing_here = playing_tid == self.search_tracks.get(i).map(TrackId::from_track);
                                self.render_track_row(ui, i, width, row_h, QueueSource::Search, playing_here);
                            }
                            if range.end + 10 >= self.search_tracks.len() && !self.loading_search && !self.search_query.trim().is_empty() { self.request_search_load(); }
                        });
                    }
                    if !self.search_tracks.is_empty() && self.loading_search {
                        self.status_line(ui, LOADING_MORE_TEXT, false);
                    }
                }
                Tab::Recommendations => {
                    let rec_status_error = status_is_error(&self.rec_status);
                    if !self.rec_loaded_once && !self.rec_loading && !rec_status_error {
                        self.request_recommendations(false);
                    }
                    ui.add_space(6.0);
                    let similar = self.rec_target.as_ref().map(|(_, caption)| format!("{SIMILAR_TO_PREFIX}{caption}"));
                    let heading = similar.as_deref().unwrap_or(TAB_RECOMMENDATIONS_LABEL);
                    let button_label = if similar.is_some() { REC_RESET_LABEL } else { REFRESH_LABEL };
                    let busy = self.rec_loading && similar.is_none();
                    self.ensure_cjk_font(ui.ctx(), heading);
                    let (row, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 34.0), egui::Sense::hover());
                    let row = row.shrink2(egui::vec2(LIST_SIDE_INSET, 0.0));
                    let button_font = theme::semibold_font(12.5);
                    let button_w = measure_label_width(ui, button_label, button_font.clone()) + 44.0;
                    let button_rect = row.with_min_x(row.max.x - button_w);
                    let mut heading_ui = ui.new_child(
                        egui::UiBuilder::new()
                            .max_rect(row.with_max_x(button_rect.min.x - 12.0))
                            .layout(egui::Layout::left_to_right(egui::Align::Center)),
                    );
                    heading_ui.add(
                        egui::Label::new(egui::RichText::new(heading).font(theme::semibold_font(16.0)).color(theme::TEXT))
                            .selectable(false)
                            .truncate(),
                    )
                    .on_hover_text(heading);
                    let resp = ui.interact(button_rect, ui.make_persistent_id("rec.refresh"), egui::Sense::click());
                    let hovered = resp.hovered() && !busy;
                    let painter = ui.painter();
                    painter.rect_filled(
                        button_rect,
                        egui::CornerRadius::same(theme::RADIUS_ROW),
                        if hovered { theme::HOVER } else { theme::SURFACE },
                    );
                    let icon_center = egui::pos2(button_rect.min.x + 20.0, button_rect.center().y);
                    if similar.is_some() {
                        draw_clear_cross(painter, icon_center, theme::ACCENT);
                    } else {
                        draw_refresh_icon(painter, icon_center, if busy { theme::MUTED } else { theme::ACCENT });
                    }
                    painter.text(
                        egui::pos2(button_rect.min.x + 33.0, button_rect.center().y),
                        egui::Align2::LEFT_CENTER,
                        button_label,
                        button_font,
                        if busy { theme::MUTED } else if hovered { theme::TEXT } else { theme::TEXT_SOFT },
                    );
                    if hovered {
                        resp.clone().on_hover_cursor(egui::CursorIcon::PointingHand);
                    }
                    if resp.clicked() && !busy {
                        self.request_generic_recommendations();
                    }
                    ui.add_space(4.0);
                    let rec_no_more_empty = self.rec_no_more
                        && self.rec_tracks.is_empty()
                        && !self.rec_loading
                        && !rec_status_error;
                    let rec_error_empty = rec_status_error && self.rec_tracks.is_empty();
                    if !rec_no_more_empty && !rec_error_empty {
                        let rec_status = self.rec_status.clone();
                        if self.status_line(ui, &rec_status, rec_status_error) { self.rec_status.clear(); }
                    }
                    let playing_tid = self.now_playing.as_ref().and_then(|np| np.track_id);
                    let list_rect = ui.available_rect_before_wrap();
                    let first_page = !self.rec_loaded_once && self.rec_tracks.is_empty();
                    if rec_error_empty {
                        if draw_error_state(ui, list_rect, "rec.retry", ERR_REC_MAIN, ERR_RETRY_SUB) {
                            self.rec_loading = false;
                            self.rec_status.clear();
                            self.request_recommendations(true);
                        }
                    } else if first_page && !rec_status_error {
                        draw_skeleton_rows(ui, list_rect, row_h);
                    } else if rec_no_more_empty {
                        draw_empty_state(ui, list_rect, EmptyIcon::Music, EMPTY_REC_NO_MORE_MAIN, Some(EMPTY_REC_NO_MORE_SUB));
                    } else {
                        let total = self.rec_tracks.len();
                        let scroll = self.track_list_scroll(ui, row_h);
                        scroll.show_rows(ui, row_h, total, |ui, range| {
                            let width = ui.available_width();
                            for i in range.clone() {
                                let playing_here = playing_tid == self.rec_tracks.get(i).map(TrackId::from_track);
                                self.render_track_row(ui, i, width, row_h, QueueSource::Recommendations, playing_here);
                            }
                            if self.rec_loaded_once && !self.rec_no_more && !self.rec_loading && !status_is_error(&self.rec_status) && range.end + 5 >= self.rec_tracks.len() {
                                self.request_recommendations(false);
                            }
                        });
                    }
                    if !self.rec_tracks.is_empty() && self.rec_loading {
                        self.status_line(ui, LOADING_MORE_TEXT, false);
                    }
                }
                Tab::Recent => {
                    let playing_tid = self.now_playing.as_ref().and_then(|np| np.track_id);
                    let list_rect = ui.available_rect_before_wrap();
                    if self.recent_tracks.is_empty() {
                        draw_empty_state(ui, list_rect, EmptyIcon::Music, EMPTY_RECENT_MAIN, None);
                    } else {
                        let total = self.recent_tracks.len();
                        let scroll = self.track_list_scroll(ui, row_h);
                        scroll.show_rows(ui, row_h, total, |ui, range| {
                            let width = ui.available_width();
                            for i in range {
                                let playing_here = playing_tid == self.recent_tracks.get(i).map(TrackId::from_track);
                                self.render_track_row(ui, i, width, row_h, QueueSource::Recent, playing_here);
                            }
                        });
                    }
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stale_request_ids_are_rejected_per_source() {
        let sources = [
            LoadSource::Tracks,
            LoadSource::Playlists,
            LoadSource::PlaylistTracks,
            LoadSource::Search,
            LoadSource::Recommendations,
            LoadSource::UserId,
        ];
        let mut ids = RequestIds::default();
        let old = sources.map(|s| ids.begin(s));
        for (i, source) in sources.into_iter().enumerate() {
            let new = ids.begin(source);
            assert!(!ids.is_current(source, old[i]));
            assert!(ids.is_current(source, new));
            for (j, other) in sources.into_iter().enumerate().skip(i + 1) {
                assert!(ids.is_current(other, old[j]));
            }
        }
        // After logout nothing in flight may be accepted, and ids must not repeat.
        let in_flight = sources.map(|s| ids.begin(s));
        ids.invalidate_all();
        for (source, id) in sources.into_iter().zip(in_flight) {
            assert!(!ids.is_current(source, id));
            assert!(ids.begin(source) > id);
        }
    }

    #[test]
    fn every_load_error_stops_automatic_retry() {
        for msg in ["captcha needed", "token expired", "timed out", "dns error", "unknown failure"] {
            assert!(status_is_error(&action_error_text(LIST_LOAD_FAILED_TEXT, msg)), "{msg}");
        }
        assert!(!status_is_error(""));
        assert!(!status_is_error(LOADING_MORE_TEXT));
    }

    fn live_track(id: i64, url: Option<&str>) -> Track {
        Track {
            artist: "A".to_string(),
            title: format!("T{id}"),
            duration_secs: Some(100),
            url: url.map(str::to_string),
            owner_id: 1,
            id,
            access_key: None,
            fallback_url: None,
            cover_small: Some("s".to_string()),
            cover_medium: Some("m".to_string()),
        }
    }

    #[test]
    fn push_live_recent_dedups_caps_and_keeps_url() {
        let mut list: Vec<Track> = Vec::new();
        for i in 0..25 {
            push_live_recent(&mut list, &live_track(i, Some("http://u")));
        }
        assert_eq!(list.len(), storage::RECENT_MAX);
        assert_eq!(list[0].id, 24);
        assert_eq!(list[0].url.as_deref(), Some("http://u"));
        push_live_recent(&mut list, &live_track(10, Some("http://v")));
        assert_eq!(list.len(), storage::RECENT_MAX);
        assert_eq!(list[0].id, 10);
        assert_eq!(list[0].url.as_deref(), Some("http://v"));
        assert_eq!(list.iter().filter(|t| t.id == 10).count(), 1);
    }

    #[test]
    fn merge_resolved_recent_fills_only_missing_urls() {
        let mut list = vec![live_track(1, None), live_track(2, Some("http://live")), live_track(3, None)];
        let resolved = vec![live_track(1, Some("http://r1")), live_track(2, Some("http://r2")), live_track(4, Some("http://r4")), live_track(3, None)];
        let merged = merge_resolved_recent(&mut list, &resolved);
        assert_eq!(merged, 1);
        assert_eq!(list.len(), 3);
        assert_eq!(list[0].url.as_deref(), Some("http://r1"));
        assert_eq!(list[0].cover_medium.as_deref(), Some("m"));
        assert_eq!(list[1].url.as_deref(), Some("http://live"));
        assert_eq!(list[2].url, None);
    }

    #[test]
    fn tab_switch_resets_selection_only_on_change() {
        assert_eq!(selection_after_switch(Tab::MyMusic, Tab::Recent, Some(3)), None);
        assert_eq!(selection_after_switch(Tab::Recent, Tab::Recent, Some(3)), Some(3));
    }

    #[test]
    fn mute_key_ignored_while_typing() {
        assert!(should_toggle_mute(true, false));
        assert!(!should_toggle_mute(true, true));
        assert!(!should_toggle_mute(false, false));
    }

    fn tid(id: i64) -> TrackId {
        TrackId { owner_id: 1, id }
    }

    #[test]
    fn never_picks_played_track() {
        let candidates = [tid(1), tid(2), tid(3)];
        let played: HashSet<TrackId> = [tid(1), tid(2)].into_iter().collect();
        let mut rng = Xorshift64::from_seed(0x1234_5678_9ABC_DEF0);
        for _ in 0..32 {
            assert_eq!(pick_shuffle_id(&candidates, &played, &mut rng, None), Some(tid(3)));
        }
    }

    #[test]
    fn returns_none_when_all_played() {
        let candidates = [tid(1), tid(2)];
        let played: HashSet<TrackId> = candidates.iter().copied().collect();
        let mut rng = Xorshift64::from_seed(0x1234_5678_9ABC_DEF0);
        assert_eq!(pick_shuffle_id(&candidates, &played, &mut rng, None), None);
    }

    #[test]
    fn skips_excluded_current_when_another_exists() {
        let candidates = [tid(1), tid(2)];
        let played = HashSet::new();
        let mut rng = Xorshift64::from_seed(0x1234_5678_9ABC_DEF0);
        for _ in 0..32 {
            let picked = pick_shuffle_id(&candidates, &played, &mut rng, Some(tid(1)));
            assert!(picked.is_some());
            assert_ne!(picked, Some(tid(1)));
        }
    }

    #[test]
    fn works_with_single_track() {
        let candidates = [tid(7)];
        let played = HashSet::new();
        let mut rng = Xorshift64::from_seed(0x1234_5678_9ABC_DEF0);
        assert_eq!(pick_shuffle_id(&candidates, &played, &mut rng, None), Some(tid(7)));
        assert_eq!(pick_shuffle_id(&candidates, &played, &mut rng, Some(tid(7))), None);
    }

    #[test]
    fn declines_track_counter() {
        assert_eq!(tracks_word(0), "\u{0442}\u{0440}\u{0435}\u{043A}\u{043E}\u{0432}");
        assert_eq!(tracks_word(1), "\u{0442}\u{0440}\u{0435}\u{043A}");
        assert_eq!(tracks_word(2), "\u{0442}\u{0440}\u{0435}\u{043A}\u{0430}");
        assert_eq!(tracks_word(5), "\u{0442}\u{0440}\u{0435}\u{043A}\u{043E}\u{0432}");
        assert_eq!(tracks_word(11), "\u{0442}\u{0440}\u{0435}\u{043A}\u{043E}\u{0432}");
        assert_eq!(tracks_word(21), "\u{0442}\u{0440}\u{0435}\u{043A}");
        assert_eq!(tracks_word(2041), "\u{0442}\u{0440}\u{0435}\u{043A}");
    }

    #[test]
    fn declines_playlist_counter() {
        assert_eq!(playlists_word(0), "\u{043F}\u{043B}\u{0435}\u{0439}\u{043B}\u{0438}\u{0441}\u{0442}\u{043E}\u{0432}");
        assert_eq!(playlists_word(1), "\u{043F}\u{043B}\u{0435}\u{0439}\u{043B}\u{0438}\u{0441}\u{0442}");
        assert_eq!(playlists_word(2), "\u{043F}\u{043B}\u{0435}\u{0439}\u{043B}\u{0438}\u{0441}\u{0442}\u{0430}");
        assert_eq!(playlists_word(5), "\u{043F}\u{043B}\u{0435}\u{0439}\u{043B}\u{0438}\u{0441}\u{0442}\u{043E}\u{0432}");
        assert_eq!(playlists_word(11), "\u{043F}\u{043B}\u{0435}\u{0439}\u{043B}\u{0438}\u{0441}\u{0442}\u{043E}\u{0432}");
        assert_eq!(playlists_word(21), "\u{043F}\u{043B}\u{0435}\u{0439}\u{043B}\u{0438}\u{0441}\u{0442}");
        assert_eq!(playlists_word(1012), "\u{043F}\u{043B}\u{0435}\u{0439}\u{043B}\u{0438}\u{0441}\u{0442}\u{043E}\u{0432}");
    }

    #[test]
    fn friendly_status_hides_raw_transport_errors() {
        assert_eq!(friendly_status(""), "");
        assert_eq!(friendly_status("error sending request"), NO_CONNECTION_TEXT);
        assert_eq!(friendly_status("request timeout"), VK_SLOW_TEXT);
        assert_eq!(friendly_status("VK API json error"), LOAD_FAILED_TEXT);
        assert!(status_is_error(NO_CONNECTION_TEXT));
        assert!(status_is_error("error sending request"));
        assert!(!status_is_error(LOADING_MORE_TEXT));
    }

    #[test]
    fn player_layout_fits_without_overlap() {
        for window in [640.0_f32, 720.0, 1280.0, 1920.0] {
            let content = egui::Rect::from_min_max(egui::pos2(PANEL_MARGIN_X, 0.0), egui::pos2(window - PANEL_MARGIN_X, PANEL_HEIGHT));
            let l = player_layout(content);
            let buttons = egui::Rect::from_center_size(l.buttons, egui::vec2(224.0, 42.0));
            for r in [l.cover, l.text, l.seek, l.speaker, l.volume, buttons] {
                assert!(content.contains_rect(r), "{window}: {r:?}");
            }
            assert!(l.cover.max.x < l.text.min.x && l.text.max.x < l.speaker.min.x && l.speaker.max.x < l.volume.min.x);
            assert!(buttons.min.y > l.text.max.y && buttons.max.y < l.seek.min.y && buttons.min.x > l.cover.max.x);
        }
        let compact = player_layout(egui::Rect::from_min_max(egui::pos2(16.0, 0.0), egui::pos2(624.0, PANEL_HEIGHT)));
        assert_eq!(compact.seek.width(), 500.0);
        assert!(compact.text.width() >= 340.0);
    }

    #[test]
    fn playlist_grid_adapts_and_stays_inside() {
        assert_eq!(playlist_grid(50.0).0, 1);
        assert_eq!(playlist_grid(600.0).0, 4);
        assert_eq!(playlist_grid(1200.0).0, 8);
        assert_eq!(playlist_grid(4000.0).0, GRID_MAX_COLUMNS);
        for width in [300.0_f32, 455.0, 600.0, 601.5, 1200.0, 4000.0] {
            let (columns, card) = playlist_grid(width);
            let used = columns as f32 * card + (columns - 1) as f32 * GRID_GAP;
            assert!(card >= GRID_MIN_CARD && (used - width).abs() < 0.01, "{width}: {columns} x {card}");
        }
    }

    #[test]
    fn filter_matches_artist_and_title_ignoring_case() {
        let mut tracks: Vec<Track> = (1..=12).map(|i| live_track(i, None)).collect();
        tracks[4].title = "\u{041F}\u{0415}\u{0421}\u{041D}\u{042F}".to_string();
        assert_eq!(filter_indices(&tracks, "  ").len(), 12);
        assert_eq!(filter_indices(&tracks, "t1"), vec![0, 9, 10, 11]);
        assert_eq!(filter_indices(&tracks, "a - T2"), vec![1]);
        assert_eq!(filter_indices(&tracks, " \u{043F}\u{0435}\u{0441}\u{043D}\u{044F} "), vec![4]);
        assert!(filter_indices(&tracks, "zzz").is_empty());
    }

    #[test]
    fn action_errors_never_show_method_or_code() {
        let raw = "\u{041E}\u{0448}\u{0438}\u{0431}\u{043A}\u{0430} \u{0437}\u{0430}\u{043F}\u{0440}\u{043E}\u{0441}\u{0430}: audio.add: (500)";
        assert_eq!(friendly_status(raw), LOAD_FAILED_TEXT);
        assert_eq!(action_error_text(ADD_FAILED_TEXT, raw), ADD_FAILED_TEXT);
        assert_eq!(action_error_text(DELETE_FAILED_TEXT, "error sending request"), NO_CONNECTION_TEXT);
        assert!(status_is_error(ADD_FAILED_TEXT) && status_is_error(DELETE_FAILED_TEXT));
    }
}

