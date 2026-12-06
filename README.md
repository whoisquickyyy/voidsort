<div align="center">

<img src="src-tauri/icons/icon.png" width="110" alt="voidsort" />

# voidsort

умный сортировщик файлов и папок: dry-run предпросмотр, поиск дубликатов, разбор проектов и фоновый демон в одном приложении

[![версия](https://img.shields.io/badge/версия-0.1.0-9E4756?style=flat-square)](https://github.com/whoisquickyyy/voidsort/releases)
[![статус](https://img.shields.io/badge/статус-бета-orange?style=flat-square)](https://github.com/whoisquickyyy/voidsort/releases)
[![платформы](https://img.shields.io/badge/платформы-windows%20%7C%20macos%20%7C%20linux-lightgrey?style=flat-square)](#сборка)

[![tauri](https://img.shields.io/badge/tauri-2-24C8DB?style=flat-square&logo=tauri&logoColor=white)](https://tauri.app)
[![svelte](https://img.shields.io/badge/svelte-5-FF3E00?style=flat-square&logo=svelte&logoColor=white)](https://svelte.dev)
[![typescript](https://img.shields.io/badge/typescript-6-3178C6?style=flat-square&logo=typescript&logoColor=white)](https://www.typescriptlang.org)
[![rust](https://img.shields.io/badge/rust-stable-000000?style=flat-square&logo=rust&logoColor=white)](https://www.rust-lang.org)

[![последний коммит](https://img.shields.io/github/last-commit/whoisquickyyy/voidsort?style=flat-square&label=последний%20коммит)](https://github.com/whoisquickyyy/voidsort/commits)
[![релиз](https://img.shields.io/github/v/release/whoisquickyyy/voidsort?style=flat-square&label=релиз)](https://github.com/whoisquickyyy/voidsort/releases)

</div>

<div align="center">

<table>
<tr>
<td width="50%"><img src="docs/screenshots/main.png" alt="главный экран" /></td>
<td width="50%"><img src="docs/screenshots/rules.png" alt="конструктор правил" /></td>
</tr>
</table>

</div>

вся тяжёлая работа крутится на собственном rust-ядре: сканер параллельно обходит
выбранную директорию, считает хеши и строит план действий без единого изменения
на диске. правила, история сессий и отслеживаемые папки лежат локально в sqlite.

## что внутри

### dry-run и поиск дубликатов

- перед любым переносом строится таблица предпросмотра (`EXECUTION_PREVIEW // DRY_RUN`):
  откуда, куда, размер и причина срабатывания правила
- параллельный обход через `walkdir` и `rayon` с фильтрацией по статусу: `все`, `перенос`,
  `дубли`, `пропуск`
- потоковое хеширование `blake3` находит точные дубликаты в целевой папке и внутри
  текущей пачки — лишние копии не затирают оригиналы, а уходят в корзину ос

### умная сортировка папок

- обычные сортировщики либо не трогают папки, либо разбирают их по файлам и ломают
  проекты; voidsort анализирует содержимое верхнего уровня и переносит папку **целиком**
- встроенные пресеты для творческих и рабочих папок:
  - проекты after effects, premiere и fl studio (`.aep`, `.prproj`, `.flp`, `.als`, `.psd`) → `Projects/Creative_&_DAW`
  - распакованные программы и утилиты (`.exe`, `.msi`, `.bat`, `.dll`) → `Apps_&_Tools`
  - паки лутов и пресетов (`.cube`, `.ffx`, `.prfpset`, `.mogrt`) → `Creative/Packs`
  - паки сэмплов и аудио (`.wav`, `.mp3`, `.mid`, `.flac`) → `Audio/Sample_Packs`
- целевые папки из правил автоматически защищены — программа не трогает собственные
  выходные директории

### конструктор правил (`если → то`)

- табличный редактор правил с приоритетами: чем меньше число, тем раньше срабатывает правило
- условия для файлов, папок или сразу обоих типов: расширения, подстрока в имени,
  мин/макс размер в мб, возраст файла в днях и расширения внутри папки (`DIR_HAS`)
- готовые пресеты «из коробки» при первом запуске: `Screenshots`, `Torrents` (`.torrent`),
  `Adobe & Video FX`, `Installers`, `DAW & MIDI`, `Mods & Packages` (`.jar`, `.mrpack`),
  `Archives`, `Audio`, `Documents`, `Media`

### фоновый демон и откат

- список отслеживаемых папок (`Downloads` по умолчанию) с отдельным тумблером `вкл / выкл`
- вотчер на `notify` + `tokio` с задержкой debounce 2.5 секунды: ждёт окончания загрузки
  и игнорирует недокачанные `.crdownload`, `.part`, `.tmp`, `.opdownload`
- безопасный перенос между разными дисками (`rename`, а при `CrossesDevices` — копирование,
  сверка размера и удаление исходника) и разрешение коллизий имён (`file_1.ext`)
- каждая сессия пишется в sqlite под своим `session_id` — кнопка `[ ОТКАТ ]` возвращает
  все файлы и папки последней сессии на исходные места

### интерфейс и автообновление

- безрамочное окно в стиле dark precision (`#09090B` / `#111114`, `1px` границы, `Inter` +
  `JetBrains Mono`), сворачивание в системный трей
- переключение языка `RU / EN` прямо в шапке без перезапуска
- проверка и установка обновлений прямо с github releases (`tauri-plugin-updater`)

## сборка

### windows

нужны node 22+, rust stable; webview2 в windows 10/11 есть из коробки.

```bash
npm install
npm run tauri dev      # разработка
npm run tauri build    # релиз + установщики
```

### macOS

нужны node 22+, rust stable и xcode command line tools (`xcode-select --install`).

```bash
npm install
npm run tauri dev      # разработка
npm run tauri build    # .app + .dmg под текущую архитектуру
```

готовые установщики лежат в
[releases](https://github.com/whoisquickyyy/voidsort/releases/latest).

## что стоит учитывать

- удалённые дубликаты отправляются в системную корзину ос — при откате `[ ОТКАТ ]`
  возвращаются перемещённые файлы и папки, а дубликаты при необходимости достаются из
  корзины вручную
- если в целевой папке лежат портативные программы или проекты, лучше использовать режим
  сканирования `ВЕРХНИЙ_УР`, чтобы не разбирать их внутренние подпапки на отдельные файлы
