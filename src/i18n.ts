// Interface translations. `uk` and `ru` are typed as `Record<Key, string>`, so a key missing in a translation
// is a compile error rather than an untranslated string in production. Language names are shown in their own
// language, so a user who landed in the wrong one can still find theirs.

export type Lang = 'en' | 'uk' | 'ru';
export const LANGUAGES: { code: Lang; label: string }[] = [
  { code: 'en', label: 'English' },
  { code: 'uk', label: 'Українська' },
  { code: 'ru', label: 'Русский' },
];

const en = {
  // Language
  sectionLanguage: 'Language',
  languageLabel: 'Interface language',

  // Discord status
  statusConnected: 'Connected',
  statusWaiting: 'Waiting for Discord…',
  statusConnecting: 'Connecting…',
  statusApprove: 'Approve the request in Discord',
  statusProblem: 'Problem',
  inChannel: 'in 🔊 {name} · {count}',
  errorRetrying: 'Retrying automatically.',
  waitHint: 'Start Discord — the app connects by itself, nothing to click.',
  noClientId: 'This build has no Discord application ID (DISCORD_CLIENT_ID missing at build time).',

  // Tabs (the others reuse the section names)
  tabApp: 'App',

  // Channels
  sectionChannels: 'Channels',
  connectToPick: 'Connect to Discord to pick channels.',
  connectToPickKept: 'Connect to Discord to pick channels (your saved list is kept).',
  server: 'Server',
  chooseServer: '— choose a server —',
  addToCycle: 'Add to cycle',
  addVoiceChannel: '— add a voice channel —',
  noChannels: 'No channels yet. Next/Previous need at least one.',
  overlayColour: 'Overlay colour',
  resetColour: 'Reset colour',
  switchNow: 'Switch now',

  // Shortcuts
  sectionShortcuts: 'Hotkeys',
  pressKeys: 'Press keys… (Esc cancels)',
  notSet: 'not set',
  actNext: 'Next channel',
  actPrev: 'Previous channel',
  actLeave: 'Leave voice',
  actToggleEdit: 'Move/resize overlay (toggle)',
  goToChannel: 'Go to channel',
  addShortcut: '+ Add shortcut',
  shortcutForChannel: '+ shortcut for a channel…',
  noShortcuts: 'No shortcuts.',
  shortcutsHint: 'Click a shortcut to record a new one. Global: works while a game is focused.',
  failedGeneric: 'failed',
  recErrKey: 'Key "{code}" can\'t be used in a global shortcut',
  recErrModifier: 'Add at least one modifier (Ctrl, Alt, Shift, Win) — otherwise the key would stop working everywhere',

  // Overlay settings
  sectionOverlay: 'Overlay',
  showOverlay: 'Show overlay',
  placement: 'Placement',
  customTag: '(custom)',
  moveResize: 'Move & resize…',
  editingOnScreen: 'Editing on screen…',
  resetBtn: 'Reset',
  resetTitle: 'Back to the default size and corner',
  snapToCorner: 'Snap to corner',
  cornerTL: 'Top left',
  cornerTR: 'Top right',
  cornerBL: 'Bottom left',
  cornerBR: 'Bottom right',
  customOption: '— custom —',
  monitor: 'Monitor',
  monitorPrimarySel: 'Primary',
  monitorLabel: 'Monitor {n} — {w}×{h}',
  primarySuffix: ' (primary)',
  visible: 'Visible',
  visAlways: 'Always',
  visInVoice: 'Only while in a voice channel',
  visOnActivity: 'Only when something happens',
  hideAfter: 'Hide after (seconds)',
  opacity: 'Opacity',
  showChannel: 'Show channel name',
  showParticipants: 'Show who is in the channel',
  showAvatars: 'Show avatars',
  maxMembers: 'Max members shown',

  // General / diagnostics / save bar
  sectionGeneral: 'General',
  startWithWindows: 'Start with Windows (minimised to tray)',
  sectionDiagnostics: 'Diagnostics',
  versionLogs: 'Version {version} · logs:',
  showLog: 'Show recent log',
  hide: 'Hide',
  save: 'Save',
  unsaved: 'Unsaved changes',
  allSaved: 'All changes saved',
  startFailed: 'Failed to start the settings UI: {error}',


  // Updates
  sectionUpdates: 'Updates',
  updCurrent: 'Current version: {version}',
  updCheck: 'Check for updates',
  updChecking: 'Checking…',
  updUpToDate: 'You have the latest version.',
  updAvailable: 'Version {version} is available.',
  updInstall: 'Install and restart',
  updDownloading: 'Downloading… {percent}%',
  updInstalling: 'Installing — the app will restart.',
  updError: 'Could not update: {message}',
  updAuto: 'Check for updates automatically',

  // Overlay window
  notInVoice: 'Not in voice',
  moreCount: '+{n} more',
  editHint: 'Drag to move · sides to resize · ↑↓←→ nudge',
  cancel: 'Cancel',
} as const;

export type Key = keyof typeof en;

const uk: Record<Key, string> = {
  sectionLanguage: 'Мова',
  languageLabel: 'Мова інтерфейсу',

  statusConnected: 'Підключено',
  statusWaiting: 'Очікування Discord…',
  statusConnecting: 'Підключення…',
  statusApprove: 'Підтвердьте запит у Discord',
  statusProblem: 'Проблема',
  inChannel: 'у 🔊 {name} · {count}',
  errorRetrying: 'Повторюю спробу автоматично.',
  waitHint: 'Запустіть Discord — застосунок підключиться сам, натискати нічого не треба.',
  noClientId: 'У цій збірці немає ідентифікатора застосунку Discord (під час збірки бракувало DISCORD_CLIENT_ID).',

  tabApp: 'Застосунок',

  sectionChannels: 'Канали',
  connectToPick: 'Підключіться до Discord, щоб обрати канали.',
  connectToPickKept: 'Підключіться до Discord, щоб обрати канали (збережений список лишається).',
  server: 'Сервер',
  chooseServer: '— оберіть сервер —',
  addToCycle: 'Додати до списку',
  addVoiceChannel: '— додати голосовий канал —',
  noChannels: 'Каналів ще немає. Для «Наступного/Попереднього» потрібен хоча б один.',
  overlayColour: 'Колір в оверлеї',
  resetColour: 'Скинути колір',
  switchNow: 'Перемкнутись зараз',

  sectionShortcuts: 'Гарячі клавіші',
  pressKeys: 'Натисніть клавіші… (Esc — скасувати)',
  notSet: 'не задано',
  actNext: 'Наступний канал',
  actPrev: 'Попередній канал',
  actLeave: 'Вийти з голосового каналу',
  actToggleEdit: 'Перемістити/змінити розмір оверлея (перемикач)',
  goToChannel: 'Перейти в канал',
  addShortcut: '+ Додати комбінацію',
  shortcutForChannel: '+ клавіша для каналу…',
  noShortcuts: 'Гарячих клавіш немає.',
  shortcutsHint: 'Натисніть на комбінацію, щоб записати нову. Глобальні: працюють, поки відкрита гра.',
  failedGeneric: 'помилка',
  recErrKey: 'Клавішу «{code}» не можна використати в глобальній комбінації',
  recErrModifier: 'Додайте хоча б одну службову клавішу (Ctrl, Alt, Shift, Win) — інакше клавіша перестане працювати всюди',

  sectionOverlay: 'Оверлей',
  showOverlay: 'Показувати оверлей',
  placement: 'Розташування',
  customTag: '(власне)',
  moveResize: 'Перемістити й змінити розмір…',
  editingOnScreen: 'Редагування на екрані…',
  resetBtn: 'Скинути',
  resetTitle: 'Повернути розмір і кут за замовчуванням',
  snapToCorner: 'Прикріпити до кута',
  cornerTL: 'Ліворуч вгорі',
  cornerTR: 'Праворуч вгорі',
  cornerBL: 'Ліворуч внизу',
  cornerBR: 'Праворуч внизу',
  customOption: '— власне —',
  monitor: 'Монітор',
  monitorPrimarySel: 'Основний',
  monitorLabel: 'Монітор {n} — {w}×{h}',
  primarySuffix: ' (основний)',
  visible: 'Видимість',
  visAlways: 'Завжди',
  visInVoice: 'Лише в голосовому каналі',
  visOnActivity: 'Лише коли щось відбувається',
  hideAfter: 'Ховати через (секунд)',
  opacity: 'Непрозорість',
  showChannel: 'Показувати назву каналу',
  showParticipants: 'Показувати, хто в каналі',
  showAvatars: 'Показувати аватари',
  maxMembers: 'Макс. учасників на екрані',

  sectionGeneral: 'Загальне',
  startWithWindows: 'Запускати разом із Windows (згорнуто в трей)',
  sectionDiagnostics: 'Діагностика',
  versionLogs: 'Версія {version} · журнал:',
  showLog: 'Показати останній журнал',
  hide: 'Сховати',
  save: 'Зберегти',
  unsaved: 'Є незбережені зміни',
  allSaved: 'Усі зміни збережено',
  startFailed: 'Не вдалося запустити сторінку налаштувань: {error}',


  sectionUpdates: 'Оновлення',
  updCurrent: 'Поточна версія: {version}',
  updCheck: 'Перевірити оновлення',
  updChecking: 'Перевірка…',
  updUpToDate: 'У вас остання версія.',
  updAvailable: 'Доступна версія {version}.',
  updInstall: 'Встановити й перезапустити',
  updDownloading: 'Завантаження… {percent}%',
  updInstalling: 'Встановлення — застосунок перезапуститься.',
  updError: 'Не вдалося оновити: {message}',
  updAuto: 'Автоматично перевіряти оновлення',

  notInVoice: 'Не в голосовому',
  moreCount: 'ще {n}',
  editHint: 'Перетягніть, щоб перемістити · боки — розмір · ↑↓←→ — зсув',
  cancel: 'Скасувати',
};

const ru: Record<Key, string> = {
  sectionLanguage: 'Язык',
  languageLabel: 'Язык интерфейса',

  statusConnected: 'Подключено',
  statusWaiting: 'Ожидание Discord…',
  statusConnecting: 'Подключение…',
  statusApprove: 'Подтвердите запрос в Discord',
  statusProblem: 'Проблема',
  inChannel: 'в 🔊 {name} · {count}',
  errorRetrying: 'Повторяю попытку автоматически.',
  waitHint: 'Запустите Discord — приложение подключится само, нажимать ничего не нужно.',
  noClientId: 'В этой сборке нет идентификатора приложения Discord (при сборке не хватало DISCORD_CLIENT_ID).',

  tabApp: 'Приложение',

  sectionChannels: 'Каналы',
  connectToPick: 'Подключитесь к Discord, чтобы выбрать каналы.',
  connectToPickKept: 'Подключитесь к Discord, чтобы выбрать каналы (сохранённый список остаётся).',
  server: 'Сервер',
  chooseServer: '— выберите сервер —',
  addToCycle: 'Добавить в список',
  addVoiceChannel: '— добавить голосовой канал —',
  noChannels: 'Каналов пока нет. Для «Следующего/Предыдущего» нужен хотя бы один.',
  overlayColour: 'Цвет в оверлее',
  resetColour: 'Сбросить цвет',
  switchNow: 'Переключиться сейчас',

  sectionShortcuts: 'Горячие клавиши',
  pressKeys: 'Нажмите клавиши… (Esc — отмена)',
  notSet: 'не задано',
  actNext: 'Следующий канал',
  actPrev: 'Предыдущий канал',
  actLeave: 'Выйти из голосового канала',
  actToggleEdit: 'Переместить/изменить размер оверлея (переключатель)',
  goToChannel: 'Перейти в канал',
  addShortcut: '+ Добавить сочетание',
  shortcutForChannel: '+ клавиша для канала…',
  noShortcuts: 'Горячих клавиш нет.',
  shortcutsHint: 'Нажмите на сочетание, чтобы записать новое. Глобальные: работают, пока открыта игра.',
  failedGeneric: 'ошибка',
  recErrKey: 'Клавишу «{code}» нельзя использовать в глобальном сочетании',
  recErrModifier: 'Добавьте хотя бы одну служебную клавишу (Ctrl, Alt, Shift, Win) — иначе клавиша перестанет работать везде',

  sectionOverlay: 'Оверлей',
  showOverlay: 'Показывать оверлей',
  placement: 'Расположение',
  customTag: '(своё)',
  moveResize: 'Переместить и изменить размер…',
  editingOnScreen: 'Редактирование на экране…',
  resetBtn: 'Сбросить',
  resetTitle: 'Вернуть размер и угол по умолчанию',
  snapToCorner: 'Прикрепить к углу',
  cornerTL: 'Слева вверху',
  cornerTR: 'Справа вверху',
  cornerBL: 'Слева внизу',
  cornerBR: 'Справа внизу',
  customOption: '— своё —',
  monitor: 'Монитор',
  monitorPrimarySel: 'Основной',
  monitorLabel: 'Монитор {n} — {w}×{h}',
  primarySuffix: ' (основной)',
  visible: 'Видимость',
  visAlways: 'Всегда',
  visInVoice: 'Только в голосовом канале',
  visOnActivity: 'Только когда что-то происходит',
  hideAfter: 'Скрывать через (секунд)',
  opacity: 'Непрозрачность',
  showChannel: 'Показывать название канала',
  showParticipants: 'Показывать, кто в канале',
  showAvatars: 'Показывать аватары',
  maxMembers: 'Макс. участников на экране',

  sectionGeneral: 'Общее',
  startWithWindows: 'Запускать вместе с Windows (свёрнуто в трей)',
  sectionDiagnostics: 'Диагностика',
  versionLogs: 'Версия {version} · журнал:',
  showLog: 'Показать последний журнал',
  hide: 'Скрыть',
  save: 'Сохранить',
  unsaved: 'Есть несохранённые изменения',
  allSaved: 'Все изменения сохранены',
  startFailed: 'Не удалось запустить страницу настроек: {error}',


  sectionUpdates: 'Обновления',
  updCurrent: 'Текущая версия: {version}',
  updCheck: 'Проверить обновления',
  updChecking: 'Проверка…',
  updUpToDate: 'У вас последняя версия.',
  updAvailable: 'Доступна версия {version}.',
  updInstall: 'Установить и перезапустить',
  updDownloading: 'Загрузка… {percent}%',
  updInstalling: 'Установка — приложение перезапустится.',
  updError: 'Не удалось обновить: {message}',
  updAuto: 'Автоматически проверять обновления',

  notInVoice: 'Не в голосовом',
  moreCount: 'ещё {n}',
  editHint: 'Перетащите, чтобы переместить · края — размер · ↑↓←→ — сдвиг',
  cancel: 'Отмена',
};

export const dictionaries: Record<Lang, Record<Key, string>> = { en, uk, ru };

let current: Lang = 'en';

/** Unknown values fall back to English (e.g. a hand-edited settings file). */
export function normalizeLang(value: string | undefined | null): Lang {
  return LANGUAGES.some((l) => l.code === value) ? (value as Lang) : 'en';
}

export function setLang(value: string | undefined | null): void {
  current = normalizeLang(value);
  document.documentElement.lang = current;
}

export function getLang(): Lang {
  return current;
}

export function t(key: Key, params?: Record<string, string | number>): string {
  let s: string = dictionaries[current][key];
  if (params) for (const [k, v] of Object.entries(params)) s = s.split(`{${k}}`).join(String(v));
  return s;
}

/** Plural category. Ukrainian and Russian have "one / few / many" (1 учасник, 2 учасники, 5 учасників; 1 участник, 2 участника, 5 участников). */
export function pluralCategory(n: number, lang: Lang = current): 'one' | 'few' | 'many' {
  if (lang === 'uk' || lang === 'ru') {
    const m10 = n % 10;
    const m100 = n % 100;
    if (m10 === 1 && m100 !== 11) return 'one';
    if (m10 >= 2 && m10 <= 4 && (m100 < 12 || m100 > 14)) return 'few';
    return 'many';
  }
  return n === 1 ? 'one' : 'many';
}

const MEMBERS: Record<Lang, { one: string; few: string; many: string }> = {
  en: { one: 'member', few: 'members', many: 'members' },
  uk: { one: 'учасник', few: 'учасники', many: 'учасників' },
  ru: { one: 'участник', few: 'участника', many: 'участников' },
};

export function membersText(n: number): string {
  return `${n} ${MEMBERS[current][pluralCategory(n)]}`;
}
