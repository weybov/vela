<div align="center">

<img src="src-tauri/icons/128x128@2x.png" width="112" alt="Vela">

# Vela

**Лёгкий и быстрый браузер для Windows на Rust**

[![Release](https://img.shields.io/github/v/release/weybov/vela?style=for-the-badge&color=2bb673&label=версия)](https://github.com/weybov/vela/releases/latest)
[![Downloads](https://img.shields.io/github/downloads/weybov/vela/total?style=for-the-badge&color=1f1f1f&label=загрузки)](https://github.com/weybov/vela/releases)
![Windows](https://img.shields.io/badge/Windows-10%20%7C%2011-1f1f1f?style=for-the-badge&logo=windows&logoColor=white)

[**Скачать для Windows**](https://github.com/weybov/vela/releases/latest/download/Vela_1.0.3_x64-setup.exe) · [Все версии](https://github.com/weybov/vela/releases)

<img src="docs/screenshots/home.png" alt="Главная страница Vela" width="100%">

</div>

## О браузере

Vela — минималистичный браузер в тёмном стиле «Night». Интерфейс написан на чистом HTML/CSS/JS, всё остальное — на Rust поверх системного движка WebView2 (Chromium). Никакого Electron и встроенного Chromium на 200 МБ: установщик весит около 20 МБ, а неактивные вкладки засыпают и освобождают память.

## Возможности

| | |
|---|---|
| 🗂 **Вкладки как в Chrome** | Перетаскивание, вынос вкладки в отдельное окно и возврат обратно, предпросмотр при наведении, сон неактивных вкладок |
| 🛡 **Встроенный VPN** | WAWE VPN (VLESS Reality на sing-box) работает только внутри браузера и не трогает остальные программы |
| 🔑 **Менеджер паролей** | Шифрованное хранилище, автоподстановка логина и пароля прямо в поля входа |
| 📺 **Мини-плеер** | Любое видео в отдельном окне поверх всех окон, с перемоткой и закреплением |
| 🧩 **Расширения** | Установка кнопкой прямо на странице Chrome Web Store и Firefox Add-ons |
| 🎨 **12 тем** | От чёрной до песочной, свой цвет акцента, компактные панели, фон главной страницы |
| 🔗 **Браузер по умолчанию** | Ссылки, письма и HTML/PDF-файлы из других программ открываются в Vela |
| 🌐 **Перевод страниц** | Перевод сайта в один клик из адресной строки |
| 📥 **Перенос данных** | Импорт закладок, истории и паролей из Chrome, Edge, Brave, Яндекс Браузера, Opera, Vivaldi |
| 🔔 **Свои окна разрешений** | Местоположение, камера, микрофон и уведомления — в стиле Vela |
| ⬆️ **Автообновление** | Подписанные обновления с уведомлением на главной странице |
| 🇷🇺 **На русском** | Интерфейс на русском языке, английский — в настройках |

## Скриншоты

<table>
  <tr>
    <td width="50%"><img src="docs/screenshots/tabs.png" alt="Вкладки"><p align="center"><sub>Вкладки и адресная строка</sub></p></td>
    <td width="50%"><img src="docs/screenshots/vpn.png" alt="VPN"><p align="center"><sub>Встроенный WAWE VPN</sub></p></td>
  </tr>
  <tr>
    <td><img src="docs/screenshots/menu.png" alt="Меню"><p align="center"><sub>Главное меню</sub></p></td>
    <td><img src="docs/screenshots/settings.png" alt="Настройки"><p align="center"><sub>Настройки</sub></p></td>
  </tr>
  <tr>
    <td><img src="docs/screenshots/permission.png" alt="Разрешения"><p align="center"><sub>Запрос разрешений сайта</sub></p></td>
    <td><img src="docs/screenshots/update.png" alt="Обновление"><p align="center"><sub>Уведомление о новой версии</sub></p></td>
  </tr>
  <tr>
    <td colspan="2"><img src="docs/screenshots/welcome.png" alt="Приветствие"><p align="center"><sub>Экран приветствия</sub></p></td>
  </tr>
</table>

## Стек

<p>
  <img src="https://img.shields.io/badge/Rust-000000?style=flat-square&logo=rust&logoColor=white" alt="Rust">
  <img src="https://img.shields.io/badge/Tauri_2-24C8DB?style=flat-square&logo=tauri&logoColor=white" alt="Tauri">
  <img src="https://img.shields.io/badge/WebView2-0078D4?style=flat-square&logo=microsoftedge&logoColor=white" alt="WebView2">
  <img src="https://img.shields.io/badge/HTML5-E34F26?style=flat-square&logo=html5&logoColor=white" alt="HTML">
  <img src="https://img.shields.io/badge/CSS3-1572B6?style=flat-square&logo=css3&logoColor=white" alt="CSS">
  <img src="https://img.shields.io/badge/JavaScript-F7DF1E?style=flat-square&logo=javascript&logoColor=black" alt="JavaScript">
  <img src="https://img.shields.io/badge/SQLite-003B57?style=flat-square&logo=sqlite&logoColor=white" alt="SQLite">
  <img src="https://img.shields.io/badge/sing--box-2bb673?style=flat-square" alt="sing-box">
  <img src="https://img.shields.io/badge/NSIS-1f1f1f?style=flat-square" alt="NSIS">
</p>

| Слой | Технологии |
|---|---|
| Ядро | Rust, Tauri 2 (multiwebview), WebView2 / Chromium |
| Нативная часть | `webview2-com`, `windows` — разрешения, диалоги, окна, масштаб, расширения |
| Интерфейс | HTML, CSS, JavaScript без фреймворков, шрифт Onest |
| Данные | SQLite (`rusqlite`), шифрование AES-GCM, импорт из Chromium-браузеров (DPAPI, PBKDF2) |
| VPN | sing-box, VLESS Reality, прокси только для браузера |
| Обновления | `tauri-plugin-updater`, подписанные релизы на GitHub |
| Установщик | NSIS |

## Структура

```
vela-browser/
├── src-tauri/
│   ├── src/
│   │   ├── main.rs        вкладки, окна, мини-плеер, обновления
│   │   ├── native.rs      WebView2 COM: разрешения, диалоги, сообщения страниц
│   │   ├── passwords.rs   менеджер паролей
│   │   ├── import.rs      перенос данных из других браузеров
│   │   ├── ext.rs         расширения
│   │   └── vpn.rs         VPN на sing-box
│   ├── icons/
│   └── tauri.conf.json
└── ui/
    ├── index.html         панель вкладок и адресная строка
    ├── overlay.html       меню, VPN, диалоги
    ├── home.html          главная страница
    ├── settings.html      настройки
    ├── mini.js            мини-плеер
    └── passwords.js       автозаполнение паролей
```

## Сборка

Нужны [Rust](https://rustup.rs), [Node.js](https://nodejs.org) и WebView2 Runtime (есть в Windows 10/11).

```powershell
git clone https://github.com/weybov/vela.git
cd vela
npm install
npm run dev
```

Установщик:

```powershell
npm run build
```

Готовый файл появится в `src-tauri/target/release/bundle/nsis/`.

## Горячие клавиши

| Клавиши | Действие |
|---|---|
| `Ctrl+T` / `Ctrl+W` | Новая вкладка / закрыть вкладку |
| `Ctrl+Tab` | Следующая вкладка |
| `Ctrl+L` | Адресная строка |
| `Ctrl+D` | Добавить в закладки |
| `Ctrl+H` / `Ctrl+J` | История / загрузки |
| `Ctrl+Shift+B` | Панель закладок |
| `Ctrl+Shift+T` | Вернуть закрытую вкладку |
| `Ctrl+колёсико`, `Ctrl++`, `Ctrl+-`, `Ctrl+0` | Масштаб страницы |
| `F11` | Во весь экран |
| `F12` | Инструменты разработчика |

<div align="center">
<sub>Vela · сделано на Rust</sub>
</div>
