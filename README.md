<p align="center">
  <img src="docs/images/cover.png" alt="Vela — лёгкий браузер для Windows, написанный на Rust" width="100%">
</p>

<p align="center">
  <a href="https://github.com/weybov/vela/releases/latest"><img src="docs/images/button.png" alt="Скачать для Windows" width="300"></a>
</p>

<p align="center">Windows 10 и 11 · установщик около 22 МБ · обновляется сам</p>

Vela работает на движке Chromium, который уже есть в Windows, поэтому не тащит с собой второй. Сайты открываются как в Chrome, а сам браузер остаётся маленьким. Вкладки, к которым вы не возвращались 15 минут, засыпают и освобождают память.

## Темы

<img src="docs/images/themes.png" alt="Главная страница Vela в пяти темах: океан, песочная, тёмная, роза и лес" width="100%">

Двенадцать тем: от чёрной до песочной. Цвет кнопок, размер панелей, форма вкладок и фон главной страницы настраиваются отдельно.

## VPN

<img src="docs/images/vpn.png" alt="Панель WAWE VPN: подключение, остаток трафика и список стран" width="100%">

WAWE VPN включается из панели браузера и действует только в нём: игры, мессенджеры и остальные программы работают напрямую. Видно, сколько трафика потрачено и какой сервер отвечает быстрее. Нужна подписка WAWE.

## Расширения

<img src="docs/images/store.png" alt="Кнопка «Установить в Vela» на странице расширения в магазине Chrome" width="100%">

Ставятся кнопкой прямо на странице Chrome Web Store или Firefox Add-ons. Старые расширения на Manifest V2 из магазина Chrome не поддерживаются: движок их больше не запускает.

## Вкладки

<img src="docs/images/tabs.png" alt="Меню вкладки: дублировать, выключить звук, закрыть остальные" width="100%">

Вкладку можно вытянуть мышью в отдельное окно и вернуть обратно. Закрытую вкладку возвращает `Ctrl+Shift+T`.

## Что ещё умеет

- **Пароли.** Хранятся на компьютере в зашифрованном виде и подставляются в поля входа.
- **Перенос данных.** Закладки, история и пароли из Chrome, Edge, Brave, Яндекс Браузера, Opera и Vivaldi.
- **Мини-плеер.** Видео с любого сайта в окошке поверх остальных окон.
- **Перевод.** Страница целиком или выделенный текст.
- **Браузер по умолчанию.** Ссылки, письма, HTML и PDF из других программ открываются в Vela.
- **Масштаб.** Запоминается отдельно для каждого сайта.

Интерфейс на русском, английский включается в настройках.

<details>
<summary><b>Горячие клавиши</b></summary>
<br>

| Клавиши | Действие |
|---|---|
| `Ctrl+T` | Новая вкладка |
| `Ctrl+W` | Закрыть вкладку |
| `Ctrl+Shift+T` | Вернуть закрытую вкладку |
| `Ctrl+Tab` | Следующая вкладка |
| `Ctrl+L` | Перейти в адресную строку |
| `Ctrl+D` | Добавить в закладки |
| `Ctrl+Shift+B` | Показать или скрыть панель закладок |
| `Ctrl+H` | История |
| `Ctrl+J` | Загрузки |
| `Ctrl` + колёсико, `Ctrl` + `+` / `-` / `0` | Масштаб страницы |
| `F11` | Во весь экран |
| `F12` | Инструменты разработчика |

</details>

## Для разработчиков

Ядро написано на Rust и [Tauri 2](https://tauri.app), страницы показывает WebView2. Интерфейс — обычные HTML, CSS и JavaScript без фреймворков. VPN работает через [sing-box](https://github.com/SagerNet/sing-box), пароли шифрует сама Windows (DPAPI).

Для сборки нужны [Rust](https://rustup.rs) и [Node.js](https://nodejs.org):

```powershell
git clone https://github.com/weybov/vela.git
cd vela
npm install
npm run dev
```

Перед первым запуском скачайте [sing-box](https://github.com/SagerNet/sing-box/releases) для Windows x64 и положите его как `src-tauri/bin/sing-box-x86_64-pc-windows-msvc.exe`: в репозитории его нет.

`npm run build` собирает установщик в `src-tauri/target/release/bundle/nsis`.

<details>
<summary><b>Где что лежит</b></summary>
<br>

| Файл | За что отвечает |
|---|---|
| `src-tauri/src/main.rs` | Окна, вкладки, масштаб, мини-плеер, обновления |
| `src-tauri/src/native.rs` | Работа с WebView2: разрешения, диалоги, клавиши |
| `src-tauri/src/ext.rs` | Установка расширений |
| `src-tauri/src/vpn.rs` | Подписка и подключение VPN |
| `src-tauri/src/passwords.rs` | Хранилище паролей |
| `src-tauri/src/import.rs` | Перенос данных из других браузеров |
| `src-tauri/src/defaults.rs` | Браузер по умолчанию |
| `ui/index.html` | Вкладки и адресная строка |
| `ui/overlay.html` | Меню, VPN и диалоги |
| `ui/theme.js` | Темы |

</details>

Шрифт — [Onest](ui/fonts/OFL.txt), флаги — [circle-flags](https://github.com/HatScripts/circle-flags).
