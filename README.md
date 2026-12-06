<div align="center">

<img src="src-tauri/icons/app-icon.svg" alt="VoidSort Logo" width="96" height="96" />

# VOIDSORT

**Кроссплатформенный умный сортировщик файлов и папок в стиле Dark Precision / Industrial Minimalism**

[![Tauri v2](https://img.shields.io/badge/Tauri-v2-24C8DB?style=flat-square&logo=tauri&logoColor=white)](https://v2.tauri.app/)
[![Rust](https://img.shields.io/badge/Rust-2024-000000?style=flat-square&logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![Svelte 5](https://img.shields.io/badge/Svelte-5-FF3E00?style=flat-square&logo=svelte&logoColor=white)](https://svelte.dev/)
[![Tailwind CSS](https://img.shields.io/badge/Tailwind-v4-06B6D4?style=flat-square&logo=tailwindcss&logoColor=white)](https://tailwindcss.com/)
[![License: MIT](https://img.shields.io/badge/License-MIT-EDEDEF?style=flat-square)](LICENSE)

*Быстрый Dry-Run предпросмотр · Поиск дубликатов через `blake3` · Умная сортировка папок целиком · Фоновый демон · Откат сессий (`UNDO`)*

</div>

---

## Интерфейс

### Главное окно (Split-View & Dry-Run Preview)
![VoidSort Main Window](docs/screenshots/main.png)

### Конструктор правил (`ЕСЛИ -> ТО` для файлов и папок)
![VoidSort Rules Constructor](docs/screenshots/rules.png)

---

## Возможности

- **Dark Precision UI:** безрамочное окно (`decorations: false`) с кастомным 32px titlebar, обсидиановой палитрой (`#09090B` / `#111114`), геометрическим гротеском `Inter` и моноширинным `JetBrains Mono` для путей, размеров и хешей.
- **Dry-Run & Параллельный сканер (`rayon` + `walkdir`):** мгновенный предпросмотр всех перемещений без изменения файлов на диске.
- **Поиск точных дубликатов (`blake3`):** потоковое хеширование находит дубликаты в целевой папке или внутри текущей сессии и безопасно отправляет их в корзину ОС (`trash`).
- **Умная сортировка существующих папок (Folder Fingerprinting):** VoidSort анализирует содержимое папок верхнего уровня и переносит их **целиком**, не разрушая структуру проектов и утилит:
  - **Creative & DAW Projects** (`.aep`, `.aepx`, `.prproj`, `.flp`, `.als`, `.psd`) -> `Projects/Creative_&_DAW`
  - **Unpacked Apps & Tools** (`.exe`, `.msi`, `.bat`, `.cmd`, `.dll`) -> `Apps_&_Tools`
  - **FX & LUT Packs** (`.cube`, `.ffx`, `.prfpset`, `.mogrt`) -> `Creative/Packs`
  - **Audio & Sample Packs** (`.wav`, `.mp3`, `.mid`, `.flac`) -> `Audio/Sample_Packs`
  - Целевые папки сортировки автоматически защищены от повторного перемещения.
- **Пресеты «из коробки»:** `Screenshots`, `Torrents` (`.torrent`), `Adobe & Video FX` (`.aep`, `.ffx`, `.prfpset`, `.cube`, `.psd`, ...), `Installers`, `DAW & MIDI` (`.mid`, `.flp`, `.fst`, `.als`), `Mods & Packages` (`.jar`, `.mrpack`), `Archives`, `Audio`, `Documents`, `Media`.
- **Безопасный перенос и `UNDO`:** корректная работа при переносе между разными дисками (`rename` -> `copy` + проверка размера + удаление), разрешение конфликтов имён (`file_1.ext`), журнал в SQLite и откат последней сессии одной кнопкой `[ ОТКАТ ]`.
- **Фоновый демон (`notify` + `tokio`) и Системный трей:** мониторинг выбранных папок (`Downloads` по умолчанию) с debounce 2.5 сек, игнорированием `.crdownload`/`.part`/`.tmp` и сворачиванием в трей.
- **Локализация `RU / EN` и автообновление с GitHub:** встроенный переключатель языка и проверка релизов через `tauri-plugin-updater`.

---

## Стек

- **Backend:** Rust (`tauri` v2, `tokio`, `notify`, `walkdir`, `rayon`, `blake3`, `rusqlite` bundled, `trash`, `chrono`, `dirs`, `tauri-plugin-updater`)
- **Frontend:** Svelte 5 (Runes), TypeScript, Tailwind CSS v4, Vite

---

## Локальная разработка и сборка

```bash
# 1. Установка зависимостей
npm install

# 2. Запуск в режиме разработки
npm run tauri dev

# 3. Проверка типов и сборка фронтенда
npm run check
npm run build

# 4. Сборка релизного установщика
npm run tauri build
```

---

## Настройка автообновления (GitHub Releases)

В проекте уже настроен `.github/workflows/release.yml` и `tauri-plugin-updater`:
1. Сгенерируйте пару ключей:
   ```bash
   npx tauri signer generate -w ~/.tauri/voidsort.key
   ```
2. Вставьте публичный ключ в `src-tauri/tauri.conf.json` (`plugins.updater.pubkey`).
3. Добавьте `TAURI_SIGNING_PRIVATE_KEY` (и `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`) в **Settings -> Secrets and variables -> Actions** вашего репозитория.
4. Создайте тег `git tag v0.1.0 && git push origin v0.1.0` — GitHub Actions автоматически соберёт и опубликует релиз с `latest.json`.
