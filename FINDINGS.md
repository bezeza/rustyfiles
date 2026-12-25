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
- Шлях установки: інсталятор пише його в `HKLM\SOFTWARE\OpenShell\OpenShell`, значення `Path` (`Src/Setup/Utility/ManualUninstall.cpp:191-196`). Якщо ключа немає, стандартна папка `%ProgramFiles%\Open-Shell` (`ManualUninstall.cpp:206`).
- Вікно хука створює `StartMenu.exe` з класом `OpenShellMenu.CStartHookWindow` і назвою `StartHookWindow` (`StartMenu.cpp:725-731`). Ці самі параметри шукає `FindWindow` в `StartMenu.cpp:708`.

## Що зроблено (гілка `feature/openshell-start`)
1. `crates/rf-win/src/dock/triggers.rs`: нові функції `openshell_exe()`, `openshell_running()`, `openshell_toggle()`. `openshell_exe()` спершу бере шлях із реєстру (`Path`), далі стандартну папку. `openshell_toggle()` запускає `StartMenu.exe -toggle` лише якщо файл є **і** запущене меню Open-Shell (вікно хука). Інакше повертає `false`.
2. `crates/rf-app/src/dock/left.rs`, `press_start`: спершу спроба `openshell_toggle()`; якщо не вдалося, старе правило.
3. `crates/rf-app/src/shell/keylayer.rs`, `GpuiActions::toggle_start`: та сама спроба на тап Win; якщо вдалося, повертає `true` (клавішу взято).

Поведінка без Open-Shell не змінилася: `openshell_toggle()` повертає `false`, далі все як було.

## Огляд коду (після першої версії зміни)
- **Виправлено**: спершу перевірялася лише стандартна папка. Тепер читається реєстр `Path`, як у самого Open-Shell.
- **Перевірено**: `StartTap` у `shell/keylayer.rs:173-182`. Якщо `toggle_start()` повертає `true`, Windows Start не викликається. Якщо `false`, спрацьовує `windows_start()`. Тобто при успішному відкритті Open-Shell Win-клавіша не відкриває Start Windows, а при помилці поведінка як раніше.
- **Перевірено**: API `FindWindowW(...).is_ok_and(...)` і `windows_registry::LOCAL_MACHINE` відповідають тим, що вже використовуються в `seer.rs:57` і `compat.rs:180` (крейт `windows` 0.62).
- **Обмеження**: `StartMenu.exe` з `-testsettings` або при натиснутому Shift (`StartMenu.cpp:641`) відкриває редактор налаштувань замість меню. Тап Win з Shift ця зміна не обходить.
- **Обмеження**: `-toggle` працює, якщо Open-Shell відповідає своїй панелі завдань Explorer. Якщо rustyfiles замінює оболонку, це не перевірено.
- **Обмеження**: коли `dock_own_start = false`, Win-клавішу обробляє Windows, а її перехоплює хук Open-Shell (зміна тут не потрібна).

## Збірка і тести
- `cargo build --release` проходить (Rust stable, MSVC). Попередження компілятора в змінених файлах (`triggers.rs`, `left.rs`, `keylayer.rs`) немає.
- `cargo test -p rf-win --lib`: 3139 пройдено, 0 провалено, 60 пропущено (`#[ignore]`), код виходу 0.
- Тести Open-Shell (7 штук у `dock/triggers.rs`) пройшли: пошук у реєстровому шляху, у стандартній папці, без папки, без `StartMenu.exe`, рішення про перехоплення.
- `cargo test -p rf-app --lib` раніше: 2570 пройдено, 0 провалено, 19 пропущено.

### Збій при завершенні тестового процесу rf-win (виправлено)
- Раніше повний `rf-win` завершувався з кодом `0xC0000005` після того, як усі тести пройшли. Збій давали тести PDF-движка Windows (`Windows.Data.Pdf`): при вивантаженні DLL під час завершення процесу движок падає.
- Програма уникає цього через `end_process_after_use` (`TerminateProcess`, `rf-app/src/lib.rs:1366-1369`). Тестовий бінарник так не завершувався.
- Виправлення: PDF-тести (`look::pdf::tests::an_open_pdf_does_not_hold_its_file`, `renders_a_page`, `time_first_page`, а також три тести в `convert_documents.rs`) запускаються в дочірньому процесі (`in_pdf_child` у `look/pdf.rs`). Дочірній процес завершується через `end_process_after_use`. Батьківський тест перевіряє код виходу дитини. Решта тестів виконується як раніше.

## Що не вдалося / не перевірено
- **Не перевірено**, чи `-toggle` працює, коли rustyfiles є оболонкою Windows (Explorer не має панелі завдань). У коді Open-Shell є запасний шлях (`WM_SYSCOMMAND SC_TASKLIST` на Progman), але в цьому режимі його поведінка невідома.
- **Не перевірено**, чи Open-Shell не конфліктує з хуком клавіатури rustyfiles при `dock_own_start = true`. Тап Win при цьому тепер іде до Open-Shell, але rustyfiles все одно встановлює свій хук.
- **Не змінено** Win-клавішу, коли `dock_own_start = false`: тоді Win обробляє Windows, а Open-Shell перехоплює її сам (його хук).
- Не запускалося на Windows з Open-Shell і rustyfiles: перевірка в розділі нижче ще за вами.

## Кроки перевірки на Windows (ThinkPad L15)
1. Встановити Open-Shell Menu у `C:\Program Files\Open-Shell` (за замовчуванням). Запустити `StartMenu.exe` один раз.
2. Зібрати rustyfiles з цієї гілки: `cargo build --release` (потрібен Rust stable, MSVC build tools).
3. Увімкнути док. Варіант A: `dock_own_start = true`; варіант B: `dock_own_start = false`.
4. Клік по кнопці Start → має відкритися меню Open-Shell.
5. Натиснути клавішу Windows (варіант A) → має відкритися меню Open-Shell.
6. Вийти з Open-Shell (правою кнопкою на Start → Exit), знову натиснути Start → має відкритися власна панель rustyfiles (старе правило).
7. Видалити `C:\Program Files\Open-Shell\StartMenu.exe` (або перейменувати) → Start має працювати як раніше.
8. Перевірити лог rustyfiles на помилки від `Command::spawn`.

## Аудит доку (часткові результати)
Переглянуто частину коду доку (`zoomwatch`, `winops`, `power`, `launch`, `iconload`, `icons`, підкласи `island`/`panel`, пари GDI) і шаблони помилок по всьому доку. Повного аудиту ~200 файлів ще немає.

Виправлено (`crates/rf-win/src/dock/icons.rs`):
- `hicon_to_bgra`: розмір 32-бітної бітмапи рахувався як `u32` (`w * h * 4`) без перевірки. Велика бітмапа іконки, яку задала інша програма, могла переповнити розмір і призвести до запису за межі буфера. Тепер розмір рахується в `usize` через `bitmap_bytes`, а бітмапи більші за 1024 px відхиляються.
- `extract_resource`: шлях довший за буфер мовчки обрізався, і `PrivateExtractIconsW` міг взяти інший файл. Тепер такий шлях повертає `None`.

Тест: `dock::icons::tests::a_bitmap_is_read_only_within_icon_sizes`.

Перевірено без знахідок (далі за шаблонами, по всьому доку):
- `unwrap`/`expect`/`panic!` поза тестами: єдиний продакшн-виклик у `rf-win/src/dock/model.rs` (захищений перевіркою `is_none`); у `rf-app/src/dock` у продакшні `band_backdrop.rs` (`inputs.unwrap()` захищений `reconcile_stop_state`) і `icon_levels.rs` (`Levels::new` гарантує непорожній набір).
- Сирі вказівники й `from_raw`: `startuser.rs` (буфер `u64` для `TOKEN_USER`), `ghost.rs` (розмір пікселів = `w*h`; вікно знищує `Drop`), `identity.rs` (перевірка меж `ProcessUserModelId`), `fullscreen.rs` (дескриптори процесів закриваються), `toastpos.rs`, `attention.rs`, `winmove.rs`, `startrecent.rs`, `calendar.rs`, `startdrag.rs`.
- `system.rs`: `POWERBROADCAST_SETTING` читається з довжиною, яку повертає ОС.

Ще не переглянуто докладно: великі файли з логікою UI (`startdrag.rs`, `startpins.rs`, `ownpins.rs`, `tray_strip.rs`, `thin.rs`, `startpage.rs`) і більшість `rf-app/src/dock` (UI, стан, підписки). Для них потрібен окремий прохід.

### Другий прохід: великі файли (продакшн-частина прочитана повністю)
- `rf-win/src/dock/startdrag.rs`, `startpins.rs`, `ownpins.rs`, `tray_strip.rs`, `thin.rs`, `tray_order.rs`, `model.rs`: логіка перевірена (порядок, перенесення, папки, слайди, вибір ярлика, файли `*.json` з перенесенням у `.broken`, злиття іконок).
- `pins.rs`: читання ярлика (`read_link`) і спільна перевірка GetPath/GetArguments/GetIconLocation: без знахідок.

Виправлено (`crates/rf-win/src/dock/startdrag.rs`):
- `link_for`: ярлик packaged-застосунку кешувався під його назвою (`кеш\Назва.lnk`). Два застосунки з однаковою назвою (різні пакети) ділили один файл, і друге перетягування давало ярлик першого. Тепер ярлик лежить у папці за id застосунку (`cached_link_path`), назва файлу не змінилась. Тест: `dock::startdrag::tests::two_packaged_apps_with_one_name_get_their_own_cached_shortcut`.

Третій прохід (продакшн-частина прочитана, знахідок немає): `panel.rs`, `size_live.rs`, `grow.rs`, `preview.rs`, `startpage.rs` (межі `clamp`, `Vec`-зрізи, таймери та черги). `band_backdrop.rs`: буфери пікселів і блокування `WINDOWS` (без вкладених захоплень). `system.rs`: ABM-повідомлення, `apply_other_bands`, `other_bar_proc`.

Ще не переглянуто: решта `system.rs` (`run`, `wndproc` крім перевірених частин), `band_backdrop.rs` (малювання глас-шару).

### Аудит `rf-app/src/dock` (UI)
Пройдено шаблонами по всьому `rf-app/src/dock`: `unwrap`/`expect`, `len() - …`, індексація з арифметикою, `as u32`/`as usize`, `unsafe`, `from_raw`, кеші за назвою. Без знахідок: `docks[0]` у `host.rs` (головний док ніколи не видаляється), `kinds[pinned+gap..]` у `reorder.rs` (зрізи в межах), `frames[row+col]` у `start_button.rs` (`DIAGONALS = 3`), `day.len() - AGENDA_LINES` у `cal_view.rs` (під `if`), `screens[0]` у `control_centre.rs` (після перевірки на порожній), `icons.rs` `len() - limit` (під `if`), `bgra.len() - bgra.len() % 4` у `tray_feed.rs`, ділення в тесті `tray_feed.rs`.

Виправлено (`crates/rf-app/src/dock/start.rs`):
- `free_link_path`: коли всі імена `Назва (n).lnk` до 999 зайняті, функція повертала вже існуючий `Назва.lnk`, і `fs::copy` перезаписував ярлик користувача на робочому столі. Тепер повертає `None`, і копію не робимо. Тест: `dock::start::tests::a_desktop_shortcut_never_goes_over_an_existing_one`.

Не виправлено (відомо): між `exists()` і `fs::copy` є вікно гонки, якщо інша програма створить той самий файл у ту мить. Практично безпечно для ярлика на робочому столі.
