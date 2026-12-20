(() => {
  const EN = {
    'Чёрная': 'Black',
    'Графит': 'Graphite',
    'Океан': 'Ocean',
    'Лес': 'Forest',
    'Вишня': 'Cherry',
    'Кофе': 'Coffee',
    'Песочная': 'Sand',
    'Мята': 'Mint',
    'Роза': 'Rose',
    'Тема, цвета и то, как выглядят панели и главная страница': 'Theme, colors, and how the toolbars and home page look',
    'Панели': 'Toolbars',
    'Размер панелей': 'Toolbar size',
    'Компактный оставляет больше места для страницы': 'Compact leaves more room for the page',
    'Обычный': 'Normal',
    'Компактный': 'Compact',
    'Форма вкладок': 'Tab shape',
    'Вкладки слиты с панелью или лежат отдельными плашками': 'Tabs join the toolbar or sit as separate pills',
    'Классическая': 'Classic',
    'Плашки': 'Pills',
    'Кнопка «Главная»': 'Home button',
    'Показывать домик рядом с адресной строкой': 'Show the home icon next to the address bar',
    'Сайты': 'Sites',
    'Масштаб страниц': 'Page zoom',
    'Для всех сайтов. Для одного сайта — Ctrl и колёсико мыши': 'For all sites. For one site, use Ctrl and the mouse wheel',
    'Оформление сайтов': 'Site appearance',
    'Для сайтов со светлой и тёмной версией': 'For sites with light and dark versions',
    'Как Vela': 'Same as Vela',
    'Светлое': 'Light',
    'Тёмное': 'Dark',
    'При теме «Как в системе» сайты тоже следуют Windows': 'With the System theme, sites follow Windows too',
    'Главная страница': 'Home page',
    'Часы': 'Clock',
    'Крупное время над строкой поиска': 'Large time above the search box',
    'Дата': 'Date',
    'День недели и число под часами': 'Weekday and date under the clock',
    'Быстрые сайты': 'Quick sites',
    'Плитки под строкой поиска': 'Tiles under the search box',
    'Фон': 'Background',
    'Свечение берёт цвет акцента': 'Glow uses the accent color',
    'Без фона': 'None',
    'Свечение': 'Glow',
    'Дюны': 'Dunes',
    'Картинка…': 'Image…',
    'Фон главной страницы изменён': 'Home page background changed',
    'Не удалось открыть картинку': 'Could not open the image',
    'По умолчанию': 'Default browser',
    'Браузер по умолчанию': 'Default browser',
    'Ссылки, письма и файлы из других программ будут открываться в Vela': 'Links, emails and files from other apps will open in Vela',
    'Vela — основной браузер': 'Vela is your default browser',
    'Vela не основной браузер': 'Vela is not your default browser',
    'Ссылки из других программ открываются здесь': 'Links from other apps open here',
    'Ссылки из других программ открывает другой браузер': 'Links from other apps open in another browser',
    'Параметры Windows': 'Windows settings',
    'Сделать основным': 'Make default',
    'Ссылки': 'Links',
    'Письма': 'Email',
    'Файлы HTML': 'HTML files',
    'Файлы PDF': 'PDF files',
    'Windows не разрешает программам менять это самим. Откроются параметры Windows на странице Vela — нажмите вверху «Установить по умолчанию». Для писем выберите Vela у пункта MAILTO.': 'Windows does not let apps change this themselves. Windows settings will open on the Vela page: click “Set default” at the top. For email, choose Vela next to MAILTO.',
    'Почта для ссылок «Написать письмо»': 'Mail service for email links',
    'Новое письмо откроется на сайте этой почты': 'A new message opens on this mail site',
    'Масштаб страницы': 'Page zoom',
    'Масштаб': 'Zoom',
    'Сбросить': 'Reset',
    'Во весь экран': 'Full screen',
    'Уменьшить (Ctrl и минус)': 'Zoom out (Ctrl and minus)',
    'Увеличить (Ctrl и плюс)': 'Zoom in (Ctrl and plus)',
    'Дублировать': 'Duplicate',
    'Включить звук': 'Unmute',
    'Выключить звук': 'Mute',
    'Закрыть остальные': 'Close others',
    'Закрыть вкладки справа': 'Close tabs to the right',
    'Вернуть закрытую вкладку': 'Reopen closed tab',
    'Прежняя подписка не от WAWE VPN — добавьте ссылку sub.wawe.plus': 'The previous subscription is not from WAWE VPN. Add a sub.wawe.plus link',
    'Подходит только подписка WAWE VPN — ссылка вида https://sub.wawe.plus/…': 'Only a WAWE VPN subscription works: a link like https://sub.wawe.plus/…',
    'Подписка обновлена': 'Subscription updated',
    'обновляем…': 'updating…',
    'обновлено только что': 'updated just now',
    'За сеанс': 'This session',
    'использовано': 'used',
    'Без лимита': 'Unlimited',
    'Блокировать': 'Block',
    'Только сейчас': 'Only this time', 'Всегда открывать': 'Always open',
    'Разрешить': 'Allow',
    'Знать ваше местоположение': 'Know your location',
    'Использовать камеру': 'Use your camera',
    'Использовать микрофон': 'Use your microphone',
    'Показывать уведомления': 'Show notifications',
    'Читать буфер обмена': 'Read the clipboard',
    'Скачивать несколько файлов': 'Download multiple files',
    'Использовать датчики движения': 'Use motion sensors',
    'Изменять файлы на компьютере': 'Edit files on your computer',
    'Использовать шрифты компьютера': 'Use your computer fonts',
    'Управлять MIDI-устройствами': 'Control MIDI devices',
    'Управлять окнами на экранах': 'Manage windows on your screens',
    'Получить дополнительный доступ': 'Get extra access',
    'Отключено': 'Disconnected', 'Подключить': 'Connect', 'Отключить': 'Disconnect', 'Локации': 'Locations',
    'Получить подписку': 'Get a subscription', 'Ссылка подписки': 'Subscription link', 'Продлить подписку': 'Renew subscription',
    'Производительность': 'Performance',
    'Экономия памяти и ресурсов компьютера': 'Save memory and computer resources',
    'Выгрузка вкладок': 'Tab unloading',
    'Выгружать неактивные вкладки': 'Unload inactive tabs',
    'Вкладка, которую давно не открывали, освобождает память. При возврате она загрузится снова. Вкладки со звуком не выгружаются.': 'A tab you have not opened for a while frees its memory. It reloads when you come back. Tabs playing sound are never unloaded.',
    'Никогда': 'Never',
    'Через 5 минут': 'After 5 minutes',
    'Через 15 минут': 'After 15 minutes',
    'Через 30 минут': 'After 30 minutes',
    'Через 1 час': 'After 1 hour',
    'Пароли': 'Passwords',
    'Перенос данных': 'Import data',
    'Пароли зашифрованы средствами Windows и хранятся только на этом компьютере': 'Passwords are encrypted by Windows and stored only on this computer',
    'Предлагать сохранять пароли': 'Offer to save passwords',
    'Vela спросит, сохранить ли пароль, когда вы входите на сайт': 'Vela will ask whether to save a password when you sign in to a site',
    'Заполнять формы входа': 'Fill in sign-in forms',
    'Подставлять сохранённый логин и пароль на сайтах': 'Insert the saved login and password on sites',
    'Сохранённые пароли': 'Saved passwords',
    'Поиск по сайтам и логинам': 'Search sites and logins',
    'Файл CSV': 'CSV file',
    'Импорт и экспорт': 'Import and export',
    'Загрузить пароли из файла CSV': 'Load passwords from a CSV file',
    'Сохранить пароли в файл CSV': 'Save passwords to a CSV file',
    'Файл будет не зашифрован — нажмите ещё раз': 'The file will not be encrypted — click again',
    'Сайт, например vk.com': 'Site, e.g. example.com',
    'Логин или почта': 'Login or email',
    'Пароль': 'Password',
    'Сохранённых паролей пока нет.': 'No saved passwords yet.',
    'Войдите на сайт — Vela предложит сохранить пароль, или перенесите пароли из другого браузера.': 'Sign in to a site and Vela will offer to save the password, or import passwords from another browser.',
    '(без логина)': '(no login)',
    'Показать пароль': 'Show password',
    'Скрыть пароль': 'Hide password',
    'Копировать пароль': 'Copy password',
    'Пароль скопирован': 'Password copied',
    'Не удалось скопировать': 'Could not copy',
    'Пароль удалён': 'Password deleted',
    'Пароль сохранён': 'Password saved',
    'Закладки, история и пароли из другого браузера': 'Bookmarks, history and passwords from another browser',
    'Vela читает данные прямо с этого компьютера и никуда их не отправляет. Если браузер защищает пароли от других программ, экспортируйте их из него в файл CSV и загрузите в разделе «Пароли».': 'Vela reads the data right from this computer and sends it nowhere. If a browser protects its passwords from other programs, export them to a CSV file and load it in the Passwords section.',
    'Не нашли других браузеров на этом компьютере. Пароли можно перенести из файла CSV — в разделе «Пароли».': 'No other browsers were found on this computer. You can import passwords from a CSV file in the Passwords section.',
    'Перенести': 'Import',
    'Переносим…': 'Importing…',
    'Если не получится — закройте тот браузер и повторите': 'If it fails, close that browser and try again',
    'Данные перенесены': 'Data imported',
    'Сохранить пароль?': 'Save password?',
    'Обновить пароль?': 'Update password?',
    'Логин': 'Login',
    'Никогда для этого сайта': 'Never for this site',
    'Не сейчас': 'Not now',
    'Показать экран приветствия': 'Show the welcome screen',
    'Добро пожаловать в Vela': 'Welcome to Vela',
    'Лёгкий и быстрый браузер': 'A light and fast browser',
    'Начать': 'Get started',
    'Пропустить настройку': 'Skip setup',
    'Выберите язык': 'Choose a language',
    'Язык меню, настроек и подсказок Vela. Его можно поменять в любой момент.': 'The language of Vela menus, settings and hints. You can change it at any time.',
    'Интерфейс на русском': 'Interface in Russian',
    'По языку Windows': 'Follows Windows language',
    'Оформление': 'Appearance',
    'Выберите тему и цвет акцента — Vela сразу примет новый вид.': 'Choose a theme and accent color — Vela changes its look right away.',
    'Она будет искать то, что вы вводите в адресную строку и на главной странице.': 'It searches for what you type in the address bar and on the home page.',
    'Перенос из другого браузера': 'Import from another browser',
    'Заберите закладки, историю и сохранённые пароли — ничего не придётся настраивать заново.': 'Bring your bookmarks, history and saved passwords — no need to set anything up again.',
    'Всё готово!': 'All set!',
    'Vela настроен. Вот что ещё умеет браузер:': 'Vela is ready. Here is what else it can do:',
    'Кнопка-щит справа от адресной строки': 'The shield button to the right of the address bar',
    'Переводчик': 'Translator',
    'Переводит страницы и выделенный текст': 'Translates pages and selected text',
    'Из Chrome Web Store и Firefox': 'From Chrome Web Store and Firefox',
    'Открыть Vela': 'Open Vela',
    'Назад': 'Back',
    'Далее': 'Next',
    'Пропустить': 'Skip',
    'Другие закладки': 'Other bookmarks',
    'Закладки с телефона': 'Mobile bookmarks',
    'Меню закладок': 'Bookmarks menu',
    'Браузер не найден': 'Browser not found',
    'Закройте браузер, из которого переносите данные, и попробуйте снова': 'Close the browser you are importing from and try again',
    'Неверный адрес сайта': 'Invalid site address',
    'Пароль не может быть пустым': 'Password cannot be empty',
    'Файл пустой': 'The file is empty',
    'В файле не найдено паролей': 'No passwords found in the file',
    'Новая вкладка': 'New tab', 'Новая вкладка (Ctrl+T)': 'New tab (Ctrl+T)', 'Закрыть вкладку': 'Close tab',
    'Свернуть': 'Minimize', 'Развернуть': 'Maximize', 'Закрыть': 'Close', 'Назад (Alt+←)': 'Back (Alt+←)',
    'Вперёд (Alt+→)': 'Forward (Alt+→)', 'Обновить (F5)': 'Reload (F5)', 'Главная': 'Home',
    'Поиск или адрес сайта': 'Search or enter address', 'Настройки и меню': 'Settings and menu',
    'Добавить в закладки (Ctrl+D)': 'Bookmark this page (Ctrl+D)', 'Изменить закладку (Ctrl+D)': 'Edit bookmark (Ctrl+D)',
    'Загрузки (Ctrl+J)': 'Downloads (Ctrl+J)', 'Расширения': 'Extensions', 'Перевести страницу': 'Translate page',
    'Страница переведена — показать оригинал': 'Page translated — show original', 'Показать оригинал': 'Show original',
    'Установить в Vela': 'Add to Vela', 'Установка…': 'Installing…', 'Установлено': 'Installed',
    'Установить это расширение в Vela': 'Install this extension in Vela',
    'Расширение установлено — открыть список расширений': 'Extension installed — open extensions',
    'Загрузка…': 'Loading…', 'Найти в интернете': 'Search the web', 'Страница': 'Page',
    'История': 'History', 'Загрузки': 'Downloads', 'Добавить в закладки': 'Bookmark this page', 'Изменить закладку': 'Edit bookmark',
    'Панель закладок': 'Bookmarks bar', 'Инструменты разработчика': 'Developer tools', 'Настройки': 'Settings',
    'Открыть': 'Open', 'Открыть в новой вкладке': 'Open in new tab', 'Изменить…': 'Edit…', 'Удалить': 'Delete',
    'Добавить закладку…': 'Add bookmark…', 'Создать папку…': 'New folder…', 'Только на главной странице': 'Only on the home page',
    'Скрыть панель закладок': 'Hide bookmarks bar', 'Открыть все': 'Open all', 'Переименовать…': 'Rename…',
    'Удалить папку': 'Delete folder', 'Папка пуста': 'Folder is empty', 'Переместить на панель': 'Move to bookmarks bar',
    'Все расширения выключены': 'All extensions are turned off', 'Управление расширениями': 'Manage extensions',
    'Дополнения Firefox': 'Firefox Add-ons', 'Закрепить на панели': 'Pin to toolbar', 'Открепить': 'Unpin', 'Закрепить': 'Pin',
    'Переводить выделенный текст': 'Translate selected text', 'Настройки перевода': 'Translation settings',
    'Нажмите ☆ в адресной строке или правой кнопкой здесь, чтобы добавить закладку': 'Click ☆ in the address bar or right-click here to add a bookmark',
    'Новая закладка': 'New bookmark', 'Закладка добавлена': 'Bookmark added', 'Название': 'Name', 'Адрес': 'Address',
    'Папка': 'Folder', 'Готово': 'Done', 'Отмена': 'Cancel', 'Сохранить': 'Save', 'Создать': 'Create',
    'Новая папка': 'New folder', 'Переименовать папку': 'Rename folder', 'например, Работа': 'e.g. Work',
    'например, habr.com': 'e.g. github.com', 'Понятно': 'Got it', 'Не удалось установить': 'Could not install',
    'Расширение': 'Extension', 'Покинуть': 'Leave', 'Остаться': 'Stay',
    'Покинуть сайт? Внесённые изменения могут не сохраниться.': 'Leave site? Changes you made may not be saved.',
    'сообщает': 'says', 'спрашивает': 'asks', 'просит ввести': 'asks for input',
    'Расширение установлено. Оно появится под значком пазла справа от адресной строки.': 'Extension installed. You will find it under the puzzle icon to the right of the address bar.',
    'Это расширение работает само на страницах сайтов — у него нет своего окна.': 'This extension works on web pages by itself — it has no window of its own.',
    'Это расширение устарело (Manifest V2): Chromium его больше не запускает': 'This extension is outdated (Manifest V2): Chromium no longer runs it',
    'Расширение не найдено или больше не поддерживается': 'Extension not found or no longer supported',
    'Дополнение не найдено': 'Add-on not found', 'Неверный адрес расширения': 'Invalid extension address',
    'Здесь появятся скачанные файлы': 'Downloaded files will appear here', 'Все загрузки': 'All downloads',
    'Пауза': 'Pause', 'Продолжить': 'Resume', 'Отменить': 'Cancel', 'Показать в папке': 'Show in folder',
    'Убрать из списка': 'Remove from list', 'Отменено': 'Canceled', 'Ошибка загрузки': 'Download failed', 'Файл': 'File',
    'готово': 'done',
    'Добавить': 'Add', 'Новый сайт': 'New site', 'Введите адрес сайта': 'Enter site address', 'Убрать': 'Remove',
    'подставится само': 'filled in automatically', 'Яндекс': 'Yandex', 'ВКонтакте': 'VK', 'Почта': 'Mail',
    'Поиск по истории': 'Search history', 'Поиск по загрузкам': 'Search downloads', 'Очистить': 'Clear',
    'Очистить список': 'Clear list', 'Очистить историю': 'Clear history', 'Точно?': 'Sure?', 'Точно очистить?': 'Clear for sure?',
    'Ничего не найдено': 'Nothing found', 'История пока пуста': 'History is empty', 'Скачанные файлы появятся здесь': 'Downloaded files will appear here',
    'Сегодня': 'Today', 'Вчера': 'Yesterday', 'Удалить из истории': 'Remove from history',
    'Поиск': 'Search', 'Внешний вид': 'Appearance', 'Язык и перевод': 'Language & translation', 'Закладки': 'Bookmarks',
    'Конфиденциальность': 'Privacy', 'О браузере': 'About Vela',
    'Где искать запросы из адресной строки и с главной страницы': 'Where queries from the address bar and home page go',
    'Поисковая система': 'Search engine', 'Адресная строка': 'Address bar', 'Поисковые подсказки': 'Search suggestions',
    'Показывать варианты запросов при вводе в адресной строке': 'Show query suggestions while typing in the address bar',
    'Тема и цвет браузера': 'Browser theme and color', 'Тема': 'Theme', 'Тёмная': 'Dark', 'Светлая': 'Light',
    'Фиолетовая': 'Purple', 'Как в системе': 'System', 'Цвет акцента': 'Accent color',
    'Цвет кнопок, переключателей и выделения': 'Color of buttons, switches and highlights', 'Свой цвет': 'Custom color',
    'Горячие клавиши': 'Keyboard shortcuts', 'Следующая вкладка': 'Next tab',
    'Язык интерфейса Vela и перевод сайтов': 'Vela interface language and website translation', 'Язык интерфейса': 'Interface language',
    'Авто': 'Auto', 'Как в Windows': 'Same as Windows', 'Русский': 'Русский', 'Русский интерфейс': 'Russian interface',
    'Рус': 'Рус', 'Перевод': 'Translation', 'Переводить на': 'Translate to',
    'Язык для перевода страниц и выделенного текста': 'Language for pages and selected text',
    'Перевод выделенного текста': 'Translate selected text', 'Выделите текст на сайте — перевод появится рядом': 'Select text on a website — the translation appears next to it',
    'Чтобы перевести всю страницу, нажмите значок перевода в адресной строке.': 'To translate a whole page, click the translate icon in the address bar.',
    'Правой кнопкой по панели закладок можно добавить закладку или создать папку': 'Right-click the bookmarks bar to add a bookmark or create a folder',
    'Показывать панель закладок': 'Show bookmarks bar', 'На всех страницах': 'On all pages', 'Панель видна всегда': 'Always visible',
    'Только на главной': 'Only on home page', 'На сайтах больше места для страницы': 'More room for websites',
    'Не показывать': 'Never', 'Закладки доступны в меню': 'Bookmarks stay in the menu', 'Мои закладки': 'My bookmarks',
    'Закладок пока нет — нажмите ☆ в адресной строке': 'No bookmarks yet — click ☆ in the address bar',
    'Расширения из Chrome Web Store и дополнения Firefox': 'Extensions from Chrome Web Store and Firefox Add-ons',
    'Где взять расширения': 'Get extensions', 'Расширения для Chrome': 'Extensions for Chrome', 'Установленные': 'Installed',
    'Расширений пока нет': 'No extensions yet', 'Параметры': 'Options', 'Точно удалить?': 'Delete for sure?',
    'Включить': 'Turn on', 'Выключить': 'Turn off', 'Расширение включено': 'Extension turned on', 'Расширение выключено': 'Extension turned off',
    'Расширение удалено': 'Extension removed', 'Закреплено на панели': 'Pinned to toolbar', 'Откреплено от панели': 'Unpinned from toolbar',
    'Откройте страницу расширения в магазине — в адресной строке появится кнопка «Установить в Vela».': 'Open an extension page in a store — an “Add to Vela” button appears in the address bar.',
    'Расширения Firefox Vela переводит в формат Chromium. Большинство работает, но дополнения, которым нужны функции только Firefox, могут работать не полностью.': 'Vela converts Firefox add-ons to the Chromium format. Most of them work, but add-ons that need Firefox-only features may work partially.',
    'Данные хранятся только на этом компьютере': 'Your data stays on this computer', 'Данные браузера': 'Browsing data',
    'История посещений': 'Browsing history', 'Cookies и кэш': 'Cookies and cache',
    'Выйти из аккаунтов на сайтах и удалить сохранённые файлы сайтов': 'Sign out of websites and delete their saved files',
    'История очищена': 'History cleared', 'Cookies и кэш очищены': 'Cookies and cache cleared', 'История пуста': 'History is empty',
    'Быстрый и лёгкий браузер, написан на Rust': 'A fast, lightweight browser written in Rust',
    'Версия 0.1.0 · движок Chromium (Microsoft WebView2)': 'Version 0.1.0 · Chromium engine (Microsoft WebView2)',
    'Браузер': 'Browser', 'Найти язык': 'Find a language',
    'Обновиться': 'Update now', 'Устанавливаем обновление, Vela перезапустится…': 'Installing the update, Vela will restart…',
    'Обновления': 'Updates', 'Обновить': 'Update', 'Позже': 'Later', 'Скрыть': 'Hide', 'Проверить': 'Check', 'Проверка…': 'Checking…', 'Повторить': 'Retry',
    'Обновление Vela': 'Vela update', 'Загрузка обновления…': 'Downloading update…', 'Не удалось обновить': 'Update failed',
    'Устанавливаем обновление, Vela перезапустится…': 'Installing the update, Vela will restart…', 'У вас последняя версия': 'You have the latest version', 'Обновлений нет': 'No updates',
    'Vela проверяет обновления при запуске': 'Vela checks for updates at startup', 'Автоматическое обновление': 'Automatic updates',
    'Новая версия скачается сама и установится, когда вы закроете браузер': 'A new version downloads by itself and installs when you close the browser',
    'Поддержка': 'Support', 'Поддержать автора': 'Support the author', 'Купить подписку': 'Get a subscription',
    'Поиск настроек': 'Search settings', 'Похожие': 'Similar', 'Точных совпадений нет — возможно, вы искали:': 'No exact matches. Did you mean:', 'Очистить': 'Clear',
    'Переводчик': 'Translator', 'Определить язык': 'Detect language', 'определён': 'detected', 'Поменять языки местами': 'Swap languages', 'Введите текст': 'Enter text',
    'Перевод': 'Translation', 'Вставить из буфера': 'Paste', 'Копировать перевод': 'Copy translation', 'Перевод скопирован': 'Translation copied', 'Найти язык': 'Find a language',
    'Недавние': 'Recent', 'Все языки': 'All languages', 'Язык не найден': 'No language found', 'Текст уже на этом языке': 'The text is already in this language',
    'Сначала введите текст, чтобы определить язык': 'Type some text first to detect its language', 'Не удалось прочитать буфер обмена': 'Could not read the clipboard',
    'Не получилось перевести. Проверьте подключение к интернету.': 'Could not translate. Check your internet connection.',
    'Разделить экран': 'Split screen', 'Выберите от 2 до 4 вкладок. Порядок выбора — порядок на экране': 'Pick 2 to 4 tabs. They appear in the order you pick them',
    'Разделить': 'Split', 'Выйти из разделения': 'Exit split screen', 'Новая вкладка рядом': 'New tab alongside', 'Убрать из разделения': 'Remove from split screen', 'Открыть рядом': 'Open alongside',
    'Купите подписку WAWE VPN: она работает прямо в Vela и помогает развивать браузер': 'Get a WAWE VPN subscription: it works right in Vela and helps the browser grow', 'Vela перезапустится после установки': 'Vela will restart after installing',
    'Новая версия Vela готова к установке': 'A new Vela version is ready to install', 'Не удалось проверить обновления': 'Could not check for updates',
    'Не удалось скачать обновление': 'Could not download the update', 'Версия …': 'Version …',
    'VPN для браузера': 'VPN for the browser', 'Работает только в Vela — остальные программы на компьютере не затрагивает.': 'Works only in Vela — other programs on your computer are not affected.',
    'Получить подписку в Telegram': 'Get a subscription in Telegram', 'затем вставьте ссылку': 'then paste the link', 'https://… ссылка подписки': 'https://… subscription link',
    'Загрузка…': 'Loading…', 'Подключено': 'Connected', 'Подключение…': 'Connecting…', 'Не подключено': 'Not connected', 'Выберите сервер': 'Choose a server',
    'Соединение успешно установлено': 'Connection established', 'Бессрочная подписка': 'Lifetime subscription', 'Подписка закончилась': 'Subscription expired',
    'нет связи': 'no response', 'Обновить подписку и пинг': 'Refresh subscription and ping', 'Удалить подписку': 'Remove subscription',
    'Нажмите ещё раз, чтобы удалить': 'Click again to remove', 'Продлить подписку в Telegram': 'Renew subscription in Telegram', 'Подписка в Telegram': 'Subscription in Telegram',
    'VPN подключён': 'VPN connected', 'VPN: подключение…': 'VPN: connecting…', 'VPN не подключился': 'VPN failed to connect',
    'Неверная ссылка подписки': 'Invalid subscription link', 'Подписка не найдена — проверьте ссылку': 'Subscription not found — check the link',
    'Не удалось загрузить подписку — проверьте интернет': 'Could not load the subscription — check your connection', 'В подписке нет серверов VLESS': 'The subscription has no VLESS servers',
    'Сервер не отвечает — попробуйте другой': 'Server is not responding — try another one', 'Этот сервер не поддерживается': 'This server is not supported',
  };
  const PATTERNS = [
    [/^обновлено (\d+) мин назад$/, 'updated $1 min ago'],
    [/^обновлено (\d+) ч назад$/, 'updated $1 h ago'],
    [/^обновлено (\d+) дн назад$/, 'updated $1 d ago'],
    [/^Сохранено страниц: (\d+)$/, 'Pages saved: $1'],
    [/^Версия (.+)$/, 'Version $1'],
    [/^Осталось (\d+) (день|дня|дней)$/, '$1 days left'],
    [/^Подключено · (\d+) мс$/, 'Connected · $1 ms'],
    [/^(\d+) мс$/, '$1 ms'],
    [/^Добавлено паролей: (\d+)$/, 'Passwords added: $1'],
    [/^Всего паролей: (\d+)$/, 'Total passwords: $1'],
    [/^Шаг (\d) из 4$/, 'Step $1 of 4'],
    [/^Сайт (.+) хочет$/, '$1 wants to'],
    [/^Открыть приложение (.+)$/, 'Open $1'],
    [/^Вышла Vela (.+)$/, 'Vela $1 is out'],
    [/^Сейчас установлена ([\d.]+)$/, 'You have $1'],
    [/^Доступна Vela (.+)$/, 'Vela $1 is available'],
    [/^Доступна версия (.+)$/, 'Version $1 is available'],
    [/^Обновить Vela до (.+)$/, 'Update Vela to $1'],
    [/^Загрузка обновления… (\d+)%$/, 'Downloading update… $1%'],
    [/^Сейчас установлена (.+)\. Обновление скачается и установится, браузер перезапустится сам\.$/, 'You have $1. The update will download and install, and the browser will restart by itself.'],
    [/^Соединение успешно установлено · (.+)$/, 'Connection established · $1'],
    [/^(.+) · без лимита$/, '$1 · unlimited'],
    [/^Папка · (\d+)$/, 'Folder · $1'],
    [/^Перевести на: (.+)$/, 'Translate to: $1'],
    [/^Перевод на: (.+)$/, 'Translating to: $1'],
    [/^Поиск: (.+)$/, 'Search: $1'],
    [/^Найти в (.+)$/, 'Search with $1'],
    [/^Поиск в (.+)$/, 'Search with $1'],
    [/^Пауза · (.+)$/, 'Paused · $1'],
    [/^Не удалось подключить расширение: (.+)$/, 'Could not load the extension: $1'],
    [/^Не удалось скачать: (.+)$/, 'Download failed: $1'],
    [/^(.+) — Vela$/, null],
  ];
  const UNITS = [[/(\d) Б(?![а-яё])/gi, '$1 B'], [/(\d) КБ/g, '$1 KB'], [/(\d) МБ/g, '$1 MB'], [/(\d) ГБ/g, '$1 GB'], [/(\d) ТБ/g, '$1 TB'],
    [/^Скачано /, 'Downloaded '], [/^Отправлено /, 'Uploaded '], [/^из /, 'of '], [/ из /g, ' of '], [/\/с(?![а-яё])/g, '/s']];

  function lang() {
    let s = {};
    try { s = JSON.parse(localStorage.getItem('vela.settings')) || {}; } catch {}
    if (s.lang === 'ru' || s.lang === 'en') return s.lang;
    return /^(ru|uk|be|kk)/i.test(navigator.language) ? 'ru' : 'en';
  }
  function tr(text) {
    const t = text.trim();
    if (!t || !/[А-Яа-яЁё]/.test(t)) return null;
    let out = EN[t];
    if (out == null) {
      for (const [re, rep] of PATTERNS) {
        const m = t.match(re);
        if (!m) continue;
        out = rep ? t.replace(re, rep) : (tr(m[1]) ?? m[1]) + ' — Vela';
        break;
      }
    }
    if (out == null) {
      let u = t;
      for (const [re, rep] of UNITS) u = u.replace(re, rep);
      if (u !== t) out = u;
    }
    if (out == null) return null;
    return text.replace(t, out);
  }

  let cur = 'ru';
  const origText = new WeakMap();
  const origAttr = new WeakMap();
  const ATTRS = ['title', 'placeholder', 'aria-label'];
  let busy = false;

  function doText(n) {
    if (cur === 'en') {
      const src = n.nodeValue;
      const out = tr(src);
      if (out != null && out !== src) { origText.set(n, src); busy = true; n.nodeValue = out; busy = false; }
    } else if (origText.has(n)) {
      busy = true; n.nodeValue = origText.get(n); busy = false; origText.delete(n);
    }
  }
  function doAttrs(el) {
    for (const a of ATTRS) {
      if (!el.hasAttribute || !el.hasAttribute(a)) continue;
      const saved = origAttr.get(el) || {};
      if (cur === 'en') {
        const v = el.getAttribute(a);
        const out = tr(v);
        if (out != null && out !== v) { saved[a] = v; origAttr.set(el, saved); busy = true; el.setAttribute(a, out); busy = false; }
      } else if (saved[a] != null) {
        busy = true; el.setAttribute(a, saved[a]); busy = false; delete saved[a];
      }
    }
  }
  function walk(root) {
    if (root.nodeType === 3) return doText(root);
    if (root.nodeType !== 1) return;
    if (root.tagName === 'SCRIPT' || root.tagName === 'STYLE') return;
    doAttrs(root);
    const w = document.createTreeWalker(root, NodeFilter.SHOW_TEXT | NodeFilter.SHOW_ELEMENT);
    for (let n; (n = w.nextNode());) {
      if (n.nodeType === 3) { if (n.parentElement && n.parentElement.tagName !== 'SCRIPT' && n.parentElement.tagName !== 'STYLE') doText(n); }
      else doAttrs(n);
    }
  }
  let origTitle = null;
  function doTitle() {
    if (cur === 'en') {
      const out = tr(document.title);
      if (out != null && out !== document.title) { origTitle = document.title; document.title = out; }
    } else if (origTitle != null) { document.title = origTitle; origTitle = null; }
  }
  function apply() {
    cur = lang();
    document.documentElement.lang = cur;
    window.VELA_LANG = cur;
    window.VELA_LOCALE = cur === 'en' ? 'en-US' : 'ru-RU';
    if (document.body) walk(document.body);
    doTitle();
  }
  window.applyVelaLang = apply;
  window.velaT = (s) => (lang() === 'en' ? (tr(s) ?? s) : s);

  const obs = new MutationObserver((list) => {
    if (busy) return;
    for (const m of list) {
      if (m.type === 'childList') m.addedNodes.forEach(walk);
      else if (m.type === 'characterData') { origText.delete(m.target); doText(m.target); }
      else if (m.type === 'attributes') {
        const saved = origAttr.get(m.target);
        if (saved) delete saved[m.attributeName];
        doAttrs(m.target);
      }
    }
  });
  function start() {
    apply();
    obs.observe(document.documentElement, { childList: true, subtree: true, characterData: true, attributes: true, attributeFilter: ATTRS });
    new MutationObserver(() => { if (!busy && cur === 'en') { origTitle = null; doTitle(); } })
      .observe(document.querySelector('title') || document.head, { childList: true, characterData: true, subtree: true });
  }
  window.VELA_LANG = lang();
  window.VELA_LOCALE = window.VELA_LANG === 'en' ? 'en-US' : 'ru-RU';
  if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', start); else start();
  addEventListener('storage', (e) => {
    if (e.key !== 'vela.settings') return;
    const l = lang();
    if (l === cur) return;
    if (/\/(index|overlay)\.html$|^\/$/.test(location.pathname)) apply(); else location.reload();
  });
})();
