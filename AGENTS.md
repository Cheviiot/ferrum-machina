# Ferrum Machina — инструкции для агентов

Единственный источник правил — **`CLAUDE.md` этой папки** (начни с блока «Правила форка Ferrum Machina» и раздела
«Работа в форке: одна ветка main»). Знания о движке — `AGENT_NOTES.md`, устройство и план — `CROSSPLATFORM.md`,
стек и Android — `STACK.md`. `README.md` — для людей: агент правит в нём только шапку/названия/ссылки форка.

Коротко:
- **Ветка одна — `main`.** Никаких `dev`, `master`, `agent/*`; готовое пушится в `origin/main`
  (`https://github.com/Cheviiot/ferrum-machina`). `upstream` — только чтение/справка.
- **Движок:** Ferrum Machina; пакет/бинарь `ferrum-machina`, библиотека `ferrum_machina` (`src/lib.rs`, `cdylib`+`rlib`;
  `src/main.rs` — тонкий десктопный вход, Android — `android_main` в `src/lib.rs`). Версия — `RELEASE` в `src/lib.rs`.
- **Доска `TASKS.md`:** перед работой `git pull` и открыть; взять «свободна» или поручение пользователя, поставить
  «в работе» с владельцем и запушить; закончив — статус и коммиты. Закрытые строки — в `TASKS-done.md`.
- **Сборка/тесты:** `cargo build --profile fast --target-dir target/agent` →
  `target/agent/fast/ferrum-machina`; `cargo test --profile fast --target-dir target/agent -- --test-threads=1`
  (на Linux только в один поток). Android — `cargo ndk … --lib` (см. `STACK.md`).
- **Окно** движка и оригинальную игру не открывать без просьбы: запуск только с `--shot`.
- **Документация:** после изменения поведения/сборки/статуса сразу обновлять `CLAUDE.md`, `AGENT_NOTES.md`, `TASKS.md`,
  `CROSSPLATFORM.md`, `STACK.md` (и шапку `README.md`), чтобы не было расхождений.
- **Отчёт пользователю — по-русски:** что сделано, чем проверено, что не проверено.
- MCP `emagent` полезен для чтения кода, но может быть не подключён — тогда `grep`/`read` нужных кусков.
