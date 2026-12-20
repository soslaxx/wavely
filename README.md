<p align="center">
  <img src="assets/logo.png" width="92" alt="">
</p>
<h1 align="center">Wavely</h1>
<p align="center">Независимый клиент VK Музыки для Windows</p>
<p align="center">
  <a href="https://github.com/soslaxx/wavely/releases/latest"><img alt="Последний релиз" src="https://img.shields.io/github/v/release/soslaxx/wavely?style=flat-square&color=5087ff&label=Wavely"></a>
  <img alt="Windows 10 и 11" src="https://img.shields.io/badge/Windows-10%20%2F%2011-1477da?style=flat-square">
  <a href="LICENSE"><img alt="BSD 2-Clause" src="https://img.shields.io/badge/license-BSD--2--Clause-7056cd?style=flat-square"></a>
</p>

<p align="center">
  <b><a href="https://github.com/soslaxx/wavely/releases/latest/download/Wavely-Setup-x64.exe">Скачать для Intel и AMD</a></b>　·　
  <b><a href="https://github.com/soslaxx/wavely/releases/latest/download/Wavely-Setup-arm64.exe">Скачать для ARM64</a></b>
</p>

![Главная Wavely с VK Миксом, библиотекой и очередью на демонстрационных данных](docs/home.png)

## Первое включение

1. Выберите **x64** для большинства ПК с Intel или AMD. Для Windows на Snapdragon выберите **ARM64**. Архитектуру можно проверить в параметрах Windows в разделе «Система → О системе → Тип системы».
2. Запустите установщик. По умолчанию он добавит Wavely в `Program Files\Wavely` и создаст ярлык в меню «Пуск». Для установки нужны права администратора.
3. Войдите в VK и дождитесь загрузки медиатеки. Нажмите **Ctrl + K**, чтобы найти первого исполнителя, или настройте VK Микс на главной.

Для встроенного видео нужен [Microsoft Edge WebView2](https://developer.microsoft.com/microsoft-edge/webview2/). Доступность музыки и видео зависит от аккаунта и каталога VK.

## Что можно делать

| | |
| --- | --- |
| **Открывать музыку** | Настраивайте VK Микс под настроение, знакомство с музыкой и язык. Переходите со страницы артиста к релизам и клипам. |
| **Собирать библиотеку** | Переключайтесь между аккаунтами, сохраняйте песни, собирайте плейлисты и возвращайтесь к недавно прослушанному. |
| **Подпевать** | Откройте текст в боковой панели или на весь экран. Для песен с разметкой доступны караоке, переход по строке и поправка времени. |
| **Настраивать плеер** | Выбирайте тему, акцентный цвет, скорость анимаций и состав главной страницы. |
| **Делиться музыкой** | Включите Discord Rich Presence для показа обложки, текущей позиции и ссылки на трек. |

### Горячие клавиши

| Действие | По умолчанию |
| --- | --- |
| Воспроизведение и пауза | `Пробел` |
| Предыдущий и следующий трек | `Ctrl` + `←` или `→` |
| Перемотка на пять секунд | `←` или `→` |
| Поиск на странице | `Ctrl` + `F` |
| Новый плейлист | `Ctrl` + `N` |
| Полный экран | `F11` |
| Экспорт лога | `Ctrl` + `Shift` + `D` |

## Если треки не загружаются

1. В разделе **Настройки → Воспроизведение** включите **Запись лога воспроизведения** и повторите ошибку. Если загрузка зависла, подождите 30 секунд.
2. **До закрытия Wavely** нажмите **Ctrl + Shift + D** или откройте **Настройки → О приложении → Экспорт лога**. Та же кнопка есть в разделе «Воспроизведение».
3. Сохраните файл `.txt`, просмотрите его и приложите к сообщению об ошибке. Укажите, где возник сбой и воспроизводятся ли другие треки.

По умолчанию запись выключена. При включённой записи Wavely хранит в памяти последние 512 событий текущего запуска. Выключение записи очищает журнал. В логе видны версия приложения, сборка Windows, этапы загрузки и коды ошибок. Названия песен, ссылки на аудио, пути к файлам и ключи входа в лог не попадают. Вы сами решаете, кому передать файл. Кнопка «Очистить» стирает события в памяти и сохраняет уже экспортированные файлы.

## Данные и конфиденциальность

- Wavely хранит ключи входа в диспетчере учётных данных Windows. Настройки, сведения о профилях, история и кэш находятся в `%LOCALAPPDATA%\Wavely`. Не прикладывайте содержимое этой папки к отчётам об ошибках.
- Если в VK нет текста с таймингами, автоматический поиск может отправить название песни и имя исполнителя в LRCLIB, NetEase, QQ Music, Genius и Lyrics.ovh.
- Discord Rich Presence по умолчанию выключен. При включении данные о прослушивании могут видеть другие пользователи Discord.

<details>
<summary><b>Сборка из исходников</b></summary>

Понадобятся Rust stable с целью MSVC, Visual Studio Build Tools с компонентами C++ и Windows SDK. Для создания установщика нужен Inno Setup 6 с русской локализацией. Команды для x64 выполняются из корня проекта в PowerShell.

```powershell
cargo test --locked
$env:RUSTFLAGS = "-Ctarget-feature=+crt-static"
cargo build --release --locked
iscc /DArch=x64 installer/Wavely.iss
```

Для ARM64 установите средства сборки MSVC и библиотеки Windows SDK для ARM64. Выполните команды в среде разработки для ARM64.

```powershell
rustup target add aarch64-pc-windows-msvc
$env:CARGO_TARGET_AARCH64_PC_WINDOWS_MSVC_RUSTFLAGS = "-Ctarget-feature=+crt-static"
cargo build --release --locked --target aarch64-pc-windows-msvc
iscc /DArch=arm64 installer/Wavely.iss
```

Установщики появятся в `release`. Для проверки интерфейса на демонстрационном каталоге запустите `cargo run --release --locked -- --review`. Снимки экранов и отчёт появятся в `review`.

</details>

---

**[soslaxx](https://soslaxx.xyz)** · [Telegram](https://t.me/soslaxx) · [VK](https://vk.ru/soslaxx) · [Сообщить об ошибке](https://github.com/soslaxx/wavely/issues)

Wavely — независимый проект. Исходный код распространяется по [BSD 2-Clause](LICENSE). В интерфейсе используются [Onest](assets/fonts/OFL.txt), [Lucide](assets/icons/LICENSE) и [Feather](assets/icons/Feather.txt).
