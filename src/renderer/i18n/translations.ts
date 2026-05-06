export const translations = {
  en: {
    appTitle: 'GP Discord Switcher',

    // Status badge
    statusDisconnected: 'Disconnected',
    statusConnecting: 'Connecting…',
    statusConnected: 'Connected',
    statusError: 'Error',

    // Connection section
    sectionDiscord: 'Discord',
    btnConnect: 'Connect to Discord',
    btnConnecting: 'Connecting…',
    btnDisconnect: 'Disconnect',
    connectedHint: 'Discord is connected. Configure your channels below.',

    // Server & Channels section
    sectionChannels: 'Server & Channels',
    connectFirst: 'Connect to Discord first to configure channels.',
    labelServer: 'Server',
    placeholderServer: '— Select a server —',
    labelAddChannel: 'Add channel to cycle list',
    placeholderChannel: '— Pick a voice channel —',
    channelOrderHint: 'Channels will be cycled in the order shown below.',
    labelCycleOrder: 'Cycle order',
    noChannels: 'No channels added yet.',
    moveUp: 'Move up',
    moveDown: 'Move down',

    // Hotkeys section
    sectionHotkeys: 'Hotkeys',
    labelHotkeyNext: 'Next channel',
    labelHotkeyPrev: 'Previous channel',
    hotkeysHint: 'Hotkeys work globally — even when the app is in the background.',

    // Hotkey recorder
    hotkeyRecording: 'Press a key combination…',
    hotkeyNotSet: 'Not set',
    hotkeyChange: 'Change',
    hotkeyCancel: 'Cancel',
    hotkeyHint: 'Press Esc to cancel. At least one modifier key required (Ctrl / Alt / Cmd).',

    // Language section
    sectionLanguage: 'Language',
    labelLanguage: 'Interface language',

    // Save
    btnSave: 'Save settings',
    btnSaved: '✓ Saved!',
  },

  uk: {
    appTitle: 'GP Discord Switcher',

    // Status badge
    statusDisconnected: 'Відключено',
    statusConnecting: 'Підключення…',
    statusConnected: 'Підключено',
    statusError: 'Помилка',

    // Connection section
    sectionDiscord: 'Discord',
    btnConnect: 'Підключитись до Discord',
    btnConnecting: 'Підключення…',
    btnDisconnect: 'Відключитись',
    connectedHint: 'Discord підключено. Налаштуйте канали нижче.',

    // Server & Channels section
    sectionChannels: 'Сервер та канали',
    connectFirst: 'Спочатку підключіться до Discord.',
    labelServer: 'Сервер',
    placeholderServer: '— Оберіть сервер —',
    labelAddChannel: 'Додати канал до списку',
    placeholderChannel: '— Оберіть голосовий канал —',
    channelOrderHint: 'Канали будуть перемикатись у порядку, вказаному нижче.',
    labelCycleOrder: 'Порядок перемикання',
    noChannels: 'Канали ще не додано.',
    moveUp: 'Вгору',
    moveDown: 'Вниз',

    // Hotkeys section
    sectionHotkeys: 'Гарячі клавіші',
    labelHotkeyNext: 'Наступний канал',
    labelHotkeyPrev: 'Попередній канал',
    hotkeysHint: 'Гарячі клавіші працюють глобально — навіть коли застосунок у фоні.',

    // Hotkey recorder
    hotkeyRecording: 'Натисніть комбінацію клавіш…',
    hotkeyNotSet: 'Не встановлено',
    hotkeyChange: 'Змінити',
    hotkeyCancel: 'Скасувати',
    hotkeyHint: 'Натисніть Esc для скасування. Потрібна хоча б одна службова клавіша (Ctrl / Alt / Cmd).',

    // Language section
    sectionLanguage: 'Мова',
    labelLanguage: 'Мова інтерфейсу',

    // Save
    btnSave: 'Зберегти налаштування',
    btnSaved: '✓ Збережено!',
  },
} as const;

export type TranslationKey = keyof typeof translations.en;
export type Translations = Record<TranslationKey, string>;
