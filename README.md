<div align="center">

<img src="assets/banner.webp" width="420" alt="shanyaActivity">

# shanyaActivity

**Красивый и лёгкий трекер экранного времени с диспетчером задач для Windows.**
Rust · egui · wgpu. Без Electron, без браузера внутри, без телеметрии.

[![Release](https://img.shields.io/github/v/release/shzanya/Win-Activity-Tracker?color=f59ac0&label=скачать)](https://github.com/shzanya/Win-Activity-Tracker/releases/latest)
[![License: MIT](https://img.shields.io/badge/license-MIT-8f2d46)](LICENSE)
![Windows 10/11](https://img.shields.io/badge/Windows-10%20%7C%2011-2b2630)
![Rust](https://img.shields.io/badge/Rust-2024-d9a6b6)

**Русский** · [English](#english)

</div>

## Два режима

| ⏱ Время | 📊 Процессы |
| --- | --- |
| Сколько вы провели в каждом приложении за день, неделю, месяц или всё время. | Живой диспетчер задач: CPU, GPU, память, все диски и процессы по приложениям. |
| Работает в фоне из трея и почти ничего не потребляет. | Включается, только пока открыт режим, и выключается, как только вы ушли. |

## Возможности

- **Treemap в цветах иконок**: самые используемые приложения сразу видно.
- **Два способа учёта**: время активного окна или время, пока приложение открыто.
- **Запущено сейчас**: что открыто и сколько уже работает.
- **История по дням**: дни раскрываются при наведении, в широком окне есть графики за 30 дней и по часам.
- **Диспетчер задач**: сортировка по CPU, GPU и ОЗУ. По правой кнопке: завершить процесс (с подтверждением), открыть расположение, свойства, поиск в интернете, копировать путь.
- **Все диски**: нажмите на плитку «Диск», и появятся все разделы: сколько занято и сколько свободно.
- **Умный статус в Discord**: игры показываются один в один как в Discord («Играет в Dota 2» с официальной иконкой), а остальные программы получают живую подпись по смыслу: «Сидит в Zen», «Кодит в VS Code», «Слушает Spotify», «Общается с Claude». Друзья видят кнопку на GitHub. Включается и выключается одной галочкой.
- **Как на macOS**: красная кнопка прячет окно в трей (учёт продолжается), жёлтая сворачивает в панель задач, зелёная переключает компактный и широкий вид. Полный выход через меню трея.
- **Русский и английский** интерфейс.
- **Данные под контролем**: автосохранение, резервные копии и экспорт в CSV.
- **Честные цифры**: если значение не измерено, вы увидите «—», а не ноль.

## Установка

1. Скачайте `shanyaActivity.exe` со страницы [Releases](https://github.com/shzanya/Win-Activity-Tracker/releases/latest).
2. Запустите. Установка не нужна.
3. В настройках включите «Запускать вместе с Windows», и трекер будет стартовать сразу в трей.

| Сочетание | Действие |
| --- | --- |
| `Ctrl+1` / `Ctrl+2` | Время / Процессы |
| `Ctrl+,` | настройки |
| `Esc` | назад |
| двойной клик по заголовку | компактный ↔ широкий вид |

| Ключ запуска | Действие |
| --- | --- |
| `--minimized` | старт в трей |
| `--processes` | сразу открыть диспетчер задач |

## Где лежат данные

Всё хранится локально в `%APPDATA%\shanyaActivity` в читаемом JSON:

```text
settings.json
days\2026\12\2026-12-08.json
backups\backup-2026-12-08_14-30-00.json
backups\export-2026-12-08_14-31-02.csv
```

Запись атомарная: сначала во временный файл, потом замена.

## Приватность

shanyaActivity не отправляет статистику, список приложений и идентификаторы никуда.
Discord получает только то, что вы видите в превью в настройках, и только через локальный канал.
Название текущего приложения уходит в статус, лишь если вы включили это отдельной галочкой.

## Сборка

```bash
cargo build --release
```

Как устроен статус Discord:

- Игры из публичного каталога Discord (`/api/v9/applications/detectable`, кэш на неделю в `%APPDATA%\shanyaActivity\detectable.json`) показываются от имени их собственного приложения Discord, поэтому видны настоящие название и иконка.
- Остальные программы показываются как «Играет в shanyaActivity» с подписью по типу программы. Иконки популярных программ берутся из [dashboard-icons](https://github.com/homarr-labs/dashboard-icons).
- Кнопку в статусе Discord показывает только другим людям, себе её не видно.
- Для форка можно задать свой Client ID при сборке: `SHANYA_DISCORD_CLIENT_ID=… cargo build --release`.

Релиз собирается GitHub Actions при пуше тега `v*`.

## Как устроено

```text
src/
  tracker.rs   фоновый учёт времени: 1 раз в секунду, EcoQoS
  monitor.rs   диспетчер задач: поток живёт только в режиме «Процессы»
  discord.rs   Rich Presence через named pipe, без сторонних библиотек
  i18n.rs      все строки интерфейса на двух языках
  storage.rs   JSON и CSV в %APPDATA%
  stats.rs     сводки, детали приложений, итоги по дням
  win/         Win32: окна, процессы, диски, трей, реестр; единственное место с unsafe
  ui/          тема, виджеты, графики, страницы
```

## English

shanyaActivity is a featherweight screen-time tracker with an on-demand task manager for Windows, written in Rust with egui and wgpu.

- Time mode: per-app screen time with a colourful treemap, running apps, hourly and daily history.
- Processes mode: CPU, GPU, memory and every drive, processes grouped by app with end task, open location, properties and search.
- Smart Discord Rich Presence: games look exactly like Discord's own (“Playing Dota 2”), other apps get a live line like “Browsing in Zen” or “Coding in VS Code”. English and Russian UI.
- Data stays on your machine in `%APPDATA%\shanyaActivity`, with backups and CSV export. No telemetry. MIT licensed.

Download the single `.exe` from [Releases](https://github.com/shzanya/Win-Activity-Tracker/releases/latest).

<div align="center">

Если трекер пригодился, поставьте ⭐: так его найдут другие.

</div>
