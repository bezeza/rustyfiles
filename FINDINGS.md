# FINDINGS: Open-Shell Menu з кнопки Start доку rustyfiles

## Що знайдено

### Кнопка Start і клавіша Windows у rustyfiles
- **Клік по кнопці Start**: `crates/rf-app/src/dock/left.rs`, функція `press_start` (близько рядка 562). Якщо `dock_own_start` увімкнено, відкривається власна панель Start доку (`dock::panel::toggle_start_on`). Інакше викликається `rf_win::dock::triggers::start_menu()`, яка імітує натискання Win.
- **Натискання клавіші Windows (власний Start)**: `crates/rf-app/src/shell/keylayer.rs`, метод `GpuiActions::toggle_start`. Рішення, чи перехоплювати Win, приймає `keylayer::wanted` (рядок ~59): `runs(WinKey) && dock_own_start`.
- **Імітація Win-клавіші**: `crates/rf-win/src/dock/triggers.rs`, `start_menu()` і `win_chord()` (SendInput з VK_LWIN).
- **Низькорівневий хук клавіатури**: `crates/rf-win/src/winkey/` (`layer.rs` — callback, `machine.rs` — визначення чистого натискання, `service.rs` — установка хука).
- **Налаштування**: `dock_own_start` (за замовчуванням `true`, `crates/rf-settings/src/lib.rs`), `shell_win_key`, UI у `crates/rf-app/src/dock_page.rs` (~рядок 657), опис залежностей у `crates/rf-app/src/settings_spec.rs` (~рядки 853–907).

### Як відкрити Open-Shell ззовні
- Публічний спосіб: `StartMenu.exe -toggle` (`Src/StartMenu/StartMenu.cpp`, рядки 589–590 — розбір аргументів; 671–710 — якщо м'ютекс процесу вже існує, команда надсилає повідомлення `OpenShellMenu.StartMenuMsg` вікну панелі завдань з `MSG_TOGGLE`).
- Обробка повідомлення: `Src/StartMenu/StartMenuDLL/StartMenuDLL.cpp`, ~рядки 3690–3700, функція `ToggleStartMenu` (рядок ~586).
- Перевірка, що меню Open-Shell працює: вікно класу `OpenShellMenu.CStartHookWindow` з назвою `StartHookWindow` (`StartMenu.cpp`, рядок 708). Використано в цій зміні.
- Шлях установки за замовчуванням: `%ProgramFiles%\Open-Shell\StartMenu.exe` (за замовчуванням установника; реєстровий ключ `HKLM\Software\OpenShell\OpenShell` не перевірявся).

## Що зроблено (гілка `feature/openshell-start`)
1. `crates/rf-win/src/dock/triggers.rs`: нові функції `openshell_exe()`, `openshell_running()`, `openshell_toggle()`. Вони запускають `StartMenu.exe -toggle` лише якщо файл є **і** запущене меню Open-Shell (вікно хука). Інакше повертають `false`.
2. `crates/rf-app/src/dock/left.rs`, `press_start`: спершу спроба `openshell_toggle()`; якщо не вдалося, старе правило.
3. `crates/rf-app/src/shell/keylayer.rs`, `GpuiActions::toggle_start`: та сама спроба на тап Win; якщо вдалося, повертає `true` (клавішу взято).

Поведінка без Open-Shell не змінилася: `openshell_toggle()` повертає `false`, далі все як було.

## Що не вдалося / не перевірено
- **Збірка й тести не запускалися.** На машині немає Rust (`cargo` не знайдено). Зміни перевірено лише читанням коду.
- **Не перевірено**, чи `-toggle` працює, коли rustyfiles є оболонкою Windows (Explorer не має панелі завдань). У коді Open-Shell є запасний шлях (`WM_SYSCOMMAND SC_TASKLIST` на Progman), але в цьому режимі його поведінка невідома.
- **Не перевірено**, чи Open-Shell не конфліктує з хуком клавіатури rustyfiles при `dock_own_start = true`. Тап Win при цьому тепер іде до Open-Shell, але rustyfiles все одно встановлює свій хук.
- **Не змінено** Win-клавішу, коли `dock_own_start = false`: тоді Win обробляє Windows, а Open-Shell перехоплює її сам (його хук).
- Вхід у `gh` не виконано, тому форк і push ще не створено.

## Кроки перевірки на Windows (ThinkPad L15)
1. Встановити Open-Shell Menu у `C:\Program Files\Open-Shell` (за замовчуванням). Запустити `StartMenu.exe` один раз.
2. Зібрати rustyfiles з цієї гілки: `cargo build --release` (потрібен Rust stable, MSVC build tools).
3. Увімкнути док. Варіант A: `dock_own_start = true`; варіант B: `dock_own_start = false`.
4. Клік по кнопці Start → має відкритися меню Open-Shell.
5. Натиснути клавішу Windows (варіант A) → має відкритися меню Open-Shell.
6. Вийти з Open-Shell (правою кнопкою на Start → Exit), знову натиснути Start → має відкритися власна панель rustyfiles (старе правило).
7. Видалити `C:\Program Files\Open-Shell\StartMenu.exe` (або перейменувати) → Start має працювати як раніше.
8. Перевірити лог rustyfiles на помилки від `Command::spawn`.
