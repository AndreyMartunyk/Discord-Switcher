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
    channelColor: 'Channel color',
    resetColor: 'Reset color',

    // Hotkeys section
    sectionHotkeys: 'Hotkeys',
    labelHotkeyNext: 'Next channel',
    labelHotkeyPrev: 'Previous channel',
    labelHotkeyOverlay: 'Toggle overlay',
    hotkeysHint: 'Hotkeys work globally — even when the app is in the background.',

    // Hotkey recorder
    hotkeyRecording: 'Press a key combination…',
    hotkeyNotSet: 'Not set',
    hotkeyChange: 'Change',
    hotkeyCancel: 'Cancel',
    hotkeyHint: 'Press Esc to cancel. At least one modifier key required (Ctrl / Alt / Cmd).',

    // General section
    sectionGeneral: 'General',
    labelLaunchAtStartup: 'Launch at startup',
    launchAtStartupHint: 'Start automatically when you log in to your computer.',

    // Language section
    sectionLanguage: 'Language',
    labelLanguage: 'Interface language',

    // Overlay section
    sectionOverlay: 'Overlay',
    labelOverlayEnabled: 'Show overlay',
    labelOverlayPosition: 'Position',
    labelOverlayOpacity: 'Visibility',
    overlayPosTopLeft: 'Top left',
    overlayPosTopRight: 'Top right',
    overlayPosBottomLeft: 'Bottom left',
    overlayPosBottomRight: 'Bottom right',
    overlayHint: 'Shows the current voice channel on screen. Works in games and fullscreen apps.',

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
    channelColor: 'Колір каналу',
    resetColor: 'Скинути колір',

    // Hotkeys section
    sectionHotkeys: 'Гарячі клавіші',
    labelHotkeyNext: 'Наступний канал',
    labelHotkeyPrev: 'Попередній канал',
    labelHotkeyOverlay: 'Показати/сховати оверлей',
    hotkeysHint: 'Гарячі клавіші працюють глобально — навіть коли застосунок у фоні.',

    // Hotkey recorder
    hotkeyRecording: 'Натисніть комбінацію клавіш…',
    hotkeyNotSet: 'Не встановлено',
    hotkeyChange: 'Змінити',
    hotkeyCancel: 'Скасувати',
    hotkeyHint: 'Натисніть Esc для скасування. Потрібна хоча б одна службова клавіша (Ctrl / Alt / Cmd).',

    // General section
    sectionGeneral: 'Загальне',
    labelLaunchAtStartup: 'Запуск при старті системи',
    launchAtStartupHint: 'Запускати автоматично при вході в систему.',

    // Language section
    sectionLanguage: 'Мова',
    labelLanguage: 'Мова інтерфейсу',

    // Overlay section
    sectionOverlay: 'Оверлей',
    labelOverlayEnabled: 'Показувати оверлей',
    labelOverlayPosition: 'Позиція',
    labelOverlayOpacity: 'Видимість',
    overlayPosTopLeft: 'Ліворуч вгорі',
    overlayPosTopRight: 'Праворуч вгорі',
    overlayPosBottomLeft: 'Ліворуч внизу',
    overlayPosBottomRight: 'Праворуч внизу',
    overlayHint: 'Показує поточний голосовий канал на екрані. Працює в іграх та повноекранних застосунках.',

    // Save
    btnSave: 'Зберегти налаштування',
    btnSaved: '✓ Збережено!',
  },
} as const;

export type TranslationKey = keyof typeof translations.en;
export type Translations = Record<TranslationKey, string>;
