### The window of the first start, and the rows that the settings share with
### it.

# The title of the window.
welcome-title = Добро пожаловать в Viareto
# The name of its only page, for a screen reader.
welcome-page = Приветствие
# Closes the window.
welcome-done = Готово
# What Viareto does, in one line.
welcome-about = Каждая ссылка открывается там, где нужно
# The same in two sentences.
welcome-about-text = Нажмите ссылку в любом приложении. Viareto откроет её в браузере, профиле или приложении по вашим правилам. Можно также выбирать каждый раз.
# Below the choice of the primary browser.
welcome-primary-help = Для ссылок, которые нужно открывать в другом месте, добавьте правила.
# The label of the text that follows.
welcome-inside = Ссылки в браузере остаются в нём

## The text for each system. "Open Copied Link" is the entry menu-open-copied,
## and the end names the place where the menu is.

welcome-inside-macos = Браузер сам открывает ссылки на своих страницах. Чтобы передать ссылку в Viareto, скопируйте её, нажмите значок в строке меню и выберите «Открыть скопированную ссылку».
welcome-inside-windows = Браузер сам открывает ссылки на своих страницах. Чтобы передать ссылку в Viareto, скопируйте её, нажмите значок в области уведомлений и выберите «Открыть скопированную ссылку».
welcome-inside-linux = Браузер сам открывает ссылки на своих страницах. Чтобы передать ссылку в Viareto, скопируйте её, нажмите значок на панели и выберите «Открыть скопированную ссылку».
# There is no icon, because the desktop has no place for one.
welcome-inside-no-icon = Браузер сам открывает ссылки на своих страницах. Чтобы передать ссылку в Viareto, скопируйте её и выберите «Открыть скопированную ссылку» в меню настроек.
# Follows the text above.
welcome-inside-extension = Расширение Viareto позволяет сделать это прямо на странице.

## The primary browser

# Gets every link that no rule handles.
primary-browser = Основной браузер
# Other words that find this row in the search of the settings.
primary-browser-search = по умолчанию, главный

## Whether Viareto is the default browser

default-is = Viareto — браузер по умолчанию
default-is-text = Ссылки, которые вы нажимаете в других приложениях, поступают в Viareto.
default-is-not = Viareto не является браузером по умолчанию
# In the warning, $status names the app that gets links and $action
# explains how to change the default. Each is a complete sentence.
default-warning = { $status } { $action }
# The label of the row while the system gives no answer, and that answer.
default-unknown = Браузер по умолчанию
default-unknown-text = Система не сообщает, какой браузер используется по умолчанию.
default-search = по умолчанию, ссылки
# The label of a command for the terminal.
default-command = Команда
default-command-search = терминал, xdg-settings
# What the user has to do. "Set default" and "Web browser" are the words of
# Windows.
default-how-command = В этой среде приложение не может сменить браузер по умолчанию. Выполните команду ниже в терминале.
default-how-settings = В Windows 11 нажмите «Задать по умолчанию» вверху открывшейся страницы. В Windows 10 выберите Viareto в разделе «Веб-браузер».
default-how-macos = macOS попросит подтвердить изменение.
default-how-windows = Выберите браузер в параметрах Windows.
default-how-linux = Достаточно одного нажатия.

## Start at login

login-start = Запускать при входе в систему
login-start-search = запуск, автозапуск, загрузка, вход, автозагрузка
login-start-help = Тогда первая ссылка откроется без задержки.
# The user has switched it off in the system. The names are those of the
# system's own settings.
login-refused-macos = Viareto отключено в системных настройках в разделе «Основные» → «Объекты входа».
login-refused-windows = Viareto отключено в разделе «Параметры» → «Приложения» → «Автозагрузка».
login-refused-linux = Среда рабочего стола не запускает Viareto.

## Rules of another link router on this computer. $router: its name.

setup-rules = Правила из { $router }
setup-rules-help = На этом компьютере настроено приложение { $router }. При нажатии кнопки Viareto прочитает его настройки и оставит их без изменений. Перед добавлением можно просмотреть правила.
setup-rules-search = импорт, другое приложение, маршрутизатор
# Reads the rules.
setup-import = Импортировать…
