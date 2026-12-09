<div align="center">

<img src="assets/banner.webp" width="300" alt="shanyaActivity">

# shanyaActivity

**Красивый и лёгкий трекер экранного времени с диспетчером задач для Windows**

Rust · egui · wgpu · один `.exe` · без Electron · без телеметрии

[![Скачать](https://img.shields.io/github/v/release/shzanya/shanyaActivity?style=for-the-badge&color=f59ac0&label=скачать&labelColor=2b2630)](https://github.com/shzanya/shanyaActivity/releases/latest)
[![Stars](https://img.shields.io/github/stars/shzanya/shanyaActivity?style=for-the-badge&color=8f2d46&labelColor=2b2630)](https://github.com/shzanya/shanyaActivity/stargazers)
[![License](https://img.shields.io/badge/license-MIT-d9a6b6?style=for-the-badge&labelColor=2b2630)](LICENSE)
![Windows](https://img.shields.io/badge/Windows-10%20%7C%2011-76707a?style=for-the-badge&labelColor=2b2630)

**Русский** · [English](#english)

<img src="assets/showcase.png" alt="shanyaActivity: экранное время и диспетчер задач">

</div>

## ⏱ Время

Сколько вы провели в каждом приложении за день, неделю, месяц или всё время. Самые используемые программы складываются в treemap в цветах их собственных иконок, а клик по приложению раскрывает его график по часам.

<p align="center">
  <img src="assets/screenshots/time.png" width="66%" alt="Экранное время, широкий вид">
  <img src="assets/screenshots/time-compact.png" width="24%" alt="Экранное время, компактный вид">
</p>

- **Два способа учёта**: время активного окна или время, пока программа открыта
- **Запущено сейчас**: что открыто и сколько уже работает, раскрывается при наведении
- **История**: графики по часам и за 30 дней, дни раскрываются при наведении
- **Исключения, пауза при бездействии**, автосохранение, резервные копии и экспорт в CSV

## 📊 Процессы

Живой диспетчер задач, который включается, только пока вы на него смотрите.

<p align="center">
  <img src="assets/screenshots/processes.png" width="66%" alt="Диспетчер задач, широкий вид">
  <img src="assets/screenshots/processes-compact.png" width="24%" alt="Диспетчер задач с дисками">
</p>

- **CPU, GPU, память и диски** с графиками за последнюю минуту
- **Процессы по приложениям** с сортировкой по CPU, GPU и ОЗУ
- **Правая кнопка**: завершить процесс (с подтверждением), открыть расположение, свойства, поиск в интернете, копировать путь
- **Все диски**: клик по плитке «Диск» показывает, сколько занято и свободно на каждом разделе

## 🎮 Discord

- **Игры один в один как в Discord**: «Играет в Dota 2» с официальной иконкой и таймером
- **Остальные программы получают живую подпись**: «Сидит в Zen», «Кодит в VS Code», «Слушает Spotify», «Общается с Claude»
- **Друзья видят кнопку** на этот репозиторий, а сам статус включается одной галочкой

## ⚙️ Настройки

<p align="center">
  <img src="assets/screenshots/settings.png" width="80%" alt="Настройки">
</p>

## ✨ Мелочи, которые приятно

- **Окно как в macOS**: красная кнопка прячет в трей (учёт продолжается), жёлтая сворачивает в панель задач, зелёная переключает компактный и широкий вид
- **Трей и автозапуск**: стартует тихо, полный выход через меню иконки
- **Русский и английский** интерфейс
- **Честные цифры**: если значение не измерено, вы увидите «—», а не ноль
- **Почти невесомый**: около 0,04 % CPU в фоне и ~90 МБ памяти, фоновые потоки в режиме EcoQoS

## Установка

1. Скачайте `shanyaActivity.exe` со страницы [Releases](https://github.com/shzanya/shanyaActivity/releases/latest)
2. Запустите, установка не нужна
3. В настройках включите «Запускать вместе с Windows», и трекер будет стартовать сразу в трей

| Сочетание | Действие |
| --- | --- |
| `Ctrl+1` / `Ctrl+2` | Время / Процессы |
| `Ctrl+,` | Настройки |
| `Esc` | Назад |
| Двойной клик по заголовку | Компактный ↔ широкий вид |

| Ключ запуска | Действие |
| --- | --- |
| `--minimized` | Старт в трей |
| `--processes` | Сразу открыть диспетчер задач |

## Данные и приватность

Всё хранится только у вас, в `%APPDATA%\shanyaActivity`, в читаемом JSON:

```text
settings.json
days\2026\12\2026-12-10.json
backups\backup-2026-12-10_14-30-00.json
backups\export-2026-12-10_14-31-02.csv
```

Запись атомарная: сначала во временный файл, потом замена.

shanyaActivity не отправляет статистику, список приложений и идентификаторы никуда. Сетевые обращения только два, и оба к Discord:

- статус через локальный канал Discord (название активной программы и время за компьютером, если статус включён);
- раз в неделю публичный каталог игр Discord, чтобы узнавать игры по exe.

## Сборка

```bash
cargo build --release
```

Для форка можно задать свой Discord Client ID: `SHANYA_DISCORD_CLIENT_ID=… cargo build --release`. Релиз собирается GitHub Actions при пуше тега `v*`.

```text
src/
  tracker.rs    фоновый учёт времени, 1 раз в секунду
  monitor.rs    диспетчер задач, поток живёт только в режиме «Процессы»
  discord.rs    Rich Presence через named pipe, без сторонних библиотек
  detectable.rs каталог игр Discord
  apps.rs       типы и иконки популярных программ
  i18n.rs       все строки на двух языках
  storage.rs    JSON и CSV в %APPDATA%
  win/          Win32: окна, процессы, диски, трей, реестр, HTTP; единственное место с unsafe
  ui/           тема, виджеты, графики, страницы
```

## English

shanyaActivity is a beautiful, featherweight screen-time tracker with an on-demand task manager for Windows, written in Rust with egui and wgpu.

- **Time**: per-app screen time as a treemap in each app's own colours, running apps, hourly and 30-day history, CSV export.
- **Processes**: CPU, GPU, memory and every drive, processes grouped by app with end task, open location, properties and search.
- **Discord**: games look exactly like Discord's own (“Playing Dota 2”), other apps get a live line like “Browsing in Zen” or “Coding in VS Code”.
- **Feels native**: macOS-style window controls, tray, autostart, English and Russian UI, ~0.04 % CPU in the background.
- **Private**: data stays in `%APPDATA%\shanyaActivity`, no telemetry. MIT licensed.

Download the single `.exe` from [Releases](https://github.com/shzanya/shanyaActivity/releases/latest).

<div align="center">

Если трекер пригодился, поставьте ⭐: так его найдут другие.

</div>
