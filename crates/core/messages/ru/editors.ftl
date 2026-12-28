### The editors for rules, modes and the arguments of a browser.

## The arguments that a browser gets on its command line
# A field with several lines.
arguments = Аргументы запуска
# A switch.
arguments-allow = Разрешить эти аргументы
# Other words that find the field.
arguments-search = командная строка, переключатель, опция, флаг, параметр
# Below the field. $link: a sign such as {link}, which stays as it is.
arguments-help = По одному на строку. На место { $link } подставляется ссылка. Без этой метки ссылка добавляется в конец. Уже запущенный браузер может пропустить часть аргументов.
# Below the switch. $count (number): how many arguments there are.
arguments-allow-rule = Правило загружено из файла. Аргумент может заставить браузер запустить программу. { $count ->
    [1] Прочтите аргумент, прежде чем разрешить его.
   *[other] Перед подтверждением проверьте все аргументы ({ $count }).
}
# As above, when only the arguments came from the file.
arguments-allow-several = Аргументы загружены из файла. Аргумент может заставить браузер запустить программу. { $count ->
    [1] Прочтите аргумент, прежде чем разрешить его.
   *[other] Перед подтверждением проверьте все аргументы ({ $count }).
}

## The window that edits a rule
# The title of a message. The reason follows.
rule-not-saved = Правило не сохранено
# The title of the window.
rule-new = Новое правило
# The title of the window.
rule-edit = Изменить правило
# The name of the only page of the window, for a screen reader.
rule = Правило
# A field with the name of a rule or a mode.
name = Название
# An example in the empty field.
rule-name-example = Рабочие ссылки
# The field is empty.
rule-name-missing = Введите название.
# A choice for the destination: the link is copied and does not open.
target-copy = Скопировать ссылку
# A choice for the destination.
target-nothing = Не открывать
# A choice: the destination of the rule.
rule-target = Открывать в
# $app: its name.
rule-web-app = { $app } — приложение на основе веб-страницы
# Such an app belongs to one web site.
rule-web-app-text = Оно принимает ссылки только на свой сайт.
# The title of a list.
rule-conditions = Условия
# The list is empty.
rule-conditions-none = Добавьте условие или укажите приложение ниже.
# The list is empty, and the rule names apps.
rule-conditions-apps = Подойдут все ссылки из указанных ниже приложений.
# Puts a new line into the list.
rule-condition-add = Добавить условие
# The rule cannot be saved like this.
rule-conditions-missing = Правилу нужно условие или приложение.
# The label of a warning. The reason follows.
rule-dead = Ни одна ссылка не подходит под это правило
# A choice: how many conditions have to match.
rule-join = Должно совпасть
# The rule comes from a newer version.
rule-join-unknown = Эта версия не поддерживает выбранный вариант, поэтому правило не сработает.
# Below that choice.
rule-join-each-one = Должно выполниться хотя бы одно условие.
# Below that choice.
rule-join-each-apps = Ссылка должна поступить из одного из указанных ниже приложений.
# Below that choice.
rule-join-each = Должно выполниться хотя бы одно условие каждого заданного типа. Адрес и параметры ссылки — разные типы условий.
# Below that choice.
rule-join-all-apps = Должны выполниться все условия, а ссылка должна поступить из одного из указанных ниже приложений.
# Below that choice.
rule-join-all = Должны выполниться все условия.
# Below that choice.
rule-join-any = Достаточно любого условия.
# Below that choice.
rule-join-any-apps = Достаточно любого условия или нажатия ссылки в одном из указанных ниже приложений.
# The label of a warning.
titles-refused = Viareto пока не может читать заголовки окон
# macOS only. $name: the name of the permission in the system's settings.
titles-refused-text = Разрешите доступ в системных настройках в разделе «Конфиденциальность и безопасность» → «{ $name }». Viareto читает заголовок только при получении ссылки и нигде его не сохраняет.
# The title of a list with links that the rule leaves out.
rule-exceptions = Исключения
# The list is empty.
rule-exceptions-none = Исключений нет.
# Puts a new line into that list.
rule-exception-add = Добавить исключение
# Chooses an app for the list.
rule-app-add = Добавить приложение…
# Below the list.
rule-exceptions-help = Если ссылка подходит под исключение, правило пропускается.
# The label of a warning. $rule: the name of another rule.
rule-hidden = Правило «{ $rule }» стоит выше
# The rule above takes the links.
rule-hidden-text = Под него подходят те же ссылки, поэтому до этого правила они не доходят.
# Puts this rule above the other one.
rule-hidden-move = Переместить выше
# The label of a text. $rule: the name of another rule.
rule-equal = Правило «{ $rule }» делает то же самое
# The rule above does the same with the links.
rule-equal-text = Оно стоит выше, поэтому до этого правила ссылки не доходят.
# The user has pressed "Move Above It". $rule: the name of the other rule.
rule-above = Это правило будет выше «{ $rule }»
# Below that.
rule-above-text = Порядок изменится после сохранения правила.
# The rule stays where it is.
rule-above-undo = Сохранить прежний порядок
# The name of a list with the apps that a click can come from.
rule-apps = Приложения
# The list is empty.
rule-apps-none = Подойдёт ссылка из любого приложения.
# For an app that is not on this computer. A dialog asks for its technical
# name.
rule-app-identity = Добавить по идентификатору…
# A switch.
rule-likely = Учитывать предполагаемый источник
# Below the list.
rule-apps-any = Для срабатывания правила достаточно нажать ссылку в одном из этих приложений.
# Below the list.
rule-apps-only = Правило будет действовать только для ссылок из этих приложений.
# Follows the text below the list.
rule-guess = Если система не сообщает источник, Viareto считает вероятным отправителем активное приложение.
# Follows the text below the list. Linux only.
rule-no-guess = Если рабочая среда не сообщает источник, правило не срабатывает.
# The title above the list of the apps.
rule-apps-title = Приложение-источник
# The label of a warning. The reason follows.
rule-unsure = Ссылки из большинства приложений могут не подойти
# The same for one app. $name: the app.
rule-unsure-app = Ссылки из { $name } могут не подойти
# A switch. The browser stays behind the window in front.
rule-background = Открывать в фоне
# A switch.
rule-new-window = Открывать в новом окне
# A switch.
rule-app-window = Открывать в окне приложения
# Below that switch.
rule-app-window-help = Окно без вкладок и адресной строки.
# A switch. A notice of the system comes.
rule-notice = Сообщать, где открылись ссылки
# Below that switch. "When a rule opened it" is notices-rules.
rule-notice-off = Сейчас этот параметр не действует. На странице «Основные» в настройках выберите «Если сработало правило».
# A choice: before or after the desktop apps of the services.
rule-position = Порядок
# Below that choice.
rule-position-help = Ссылки сервисов вроде Zoom открываются в их настольных приложениях. Чтобы правило применялось к тем же ссылкам, поставьте его выше.
# The rule has no script any more.
script-remove = Удалить скрипт
# Below the buttons for the script.
rule-script-help = Скрипт изменит ссылку после того, как сработает правило.
# The title of the switches for the rule.
rule-options = Параметры
# A field. The rule is tried with this link, and nothing opens.
sample-link = Проверить ссылку
# A choice: the link comes from an app that the rule does not name.
sample-app-other = Другое приложение
# A choice: the app of the link in the test.
sample-app = Приложение-источник
# A condition, and a choice in the test: which keys are down during the click.
condition-keys = Нажатые клавиши
# A condition, and a choice in the test: from a click, the clipboard, the
# share menu and so on.
condition-channel = Способ получения
# A condition, and a field in the test: the title of the window with the
# click.
condition-title = Заголовок окна
# An example for the title of a window. Acme is a company that nobody has.
condition-title-example = Команда Acme
# The label of what the test says.
result = Результат
# The title of the part that tries a rule or a script.
test = Проверка
# The field for the link is empty.
sample-none = Введите ссылку, чтобы узнать, сработает ли правило.
# What the user has typed for the test.
sample-no-link = Это не ссылка.
sample-no-condition = У правила нет условий.
# Other conditions have a mistake and were left out.
sample-hit-fine = Ссылка соответствует условиям. Ошибок нет.
sample-hit-all = Выполнены все условия правила.
# The link comes from an app that the rule names.
sample-hit-app = Правило сработало по приложению.
sample-miss = Ссылка не подходит под правило.
# $why: the reason, as a part of a sentence.
sample-miss-why = Правило не сработало, так как { $why }.
# The field in the dialog is empty.
identity-missing = Введите идентификатор приложения.
# The title above the choices for the destination.
target-browsers = Браузеры
# A choice for the order.
position-before = До настольных приложений
# A choice for the order.
position-after = После настольных приложений
# The title of a panel that chooses an app.
choose-app-target = Выберите приложение, в котором будут открываться ссылки.
# The title of a panel that chooses an app.
choose-app-source = Выберите приложение, из которого поступают ссылки.
# The title of a panel that chooses an app.
choose-app-exception = Выберите приложение, ссылки из которого пропустят это правило.
# Below the field. Info.plist is a file in an app.
identity-macos = Идентификатор пакета приложения из его файла Info.plist.
# Below the field, on Windows.
identity-windows = Имя, под которым приложение зарегистрировано для открытия ссылок, или его исполняемый файл.
# Below the field, on Linux.
identity-linux = Имя файла приложения без расширения .desktop.
# A field for the technical name of an app.
identity = Идентификатор
# The title of a dialog.
identity-title = Добавить приложение по идентификатору
# A question when the window closes.
rule-save-new = Сохранить новое правило?
# A question when the window closes. $rule: the name of the rule.
rule-save-changes = Сохранить изменения в правиле «{ $rule }»?
# Below that question.
save-lost = Если не сохранить изменения, они будут потеряны.
# The rule probably does not do what the user wants.
rule-save-anyway = Всё равно сохранить
# Closes the window without the changes.
save-not = Не сохранять
# Viareto corrects the condition as the message says.
rule-correct = Исправить и сохранить
# The title of a question. The reasons follow.
rule-doubt-dead = Это правило никогда не сработает
# The title of a question. The reasons follow.
rule-doubt = Сохранить это правило?

## The conditions of a rule
# Between alternatives in a condition with a fixed set of values.
condition-or = {" "}или{" "}
# The field of a condition is empty.
condition-empty = Введите значение или удалите условие.
# The rule comes from a newer version.
condition-unknown = Эта версия не поддерживает такой тип условия.
# A choice: how many conditions have to match. The address, parameters, keys,
# way the link came, window title and source apps are separate kinds.
join-each = По одному условию каждого типа
# A choice.
join-all = Все условия
# A choice.
join-any = Любое условие
# A choice that this version does not know.
join-unknown = Задано в другой версии
# A choice for the held keys.
keys-none = Без клавиш
# A kind of condition.
condition-domain = Домен
# A kind of condition.
condition-hostname = Точное имя узла
# A kind of condition: amazon.de as well as amazon.com.
condition-site = Сайт в любой стране
# A kind of condition.
condition-prefix = Начало ссылки
# A kind of condition.
condition-contains = Текст в ссылке
# A kind of condition: what stands behind the question mark of a link.
condition-parameter = Параметр
# A kind of condition.
condition-regex = Регулярное выражение
# An example in the empty field.
condition-domain-example = example.com, example.org
# An example in the empty field.
condition-site-example = youtube, google
# What the kind of condition means. The example is condition-title-example.
condition-title-means = «Команда Acme» может находиться в любой части заголовка окна, в котором нажали ссылку.
# What the kind of condition means.
condition-domain-means = example.com охватывает сам сайт и его поддомены, например docs.example.com. Разделяйте домены запятыми.
# What the kind of condition means.
condition-hostname-means = Для example.com подойдёт только этот узел. docs.example.com не подойдёт.
# What the kind of condition means.
condition-prefix-means = example.com/docs/ охватывает все страницы в этом разделе. Не указывайте https:// и www.
# What the kind of condition means.
condition-contains-means = /issues/ может находиться в любом месте ссылки.
# What the kind of condition means.
condition-site-means = Для youtube подойдут youtube.com, www.youtube.co.uk и m.youtube.de. Адрес youtube.example.com не подойдёт. Разделяйте названия запятыми.
# What the kind of condition means.
condition-parameter-means = account=work находит параметр ?account=work в любой позиции. Укажите только account для любого значения или замените часть текста звёздочкой, например account=work-*.
# What the kind of condition means.
condition-channel-means = нажатие ссылки в приложении или другой способ передачи ссылки в Viareto.

## The ways in which a link can come, as choices
way-click = Нажатие ссылки в приложении
# A feature of Apple's devices.
way-handoff = Handoff
way-share = Меню «Поделиться»
# A menu of macOS.
way-services = Меню «Службы»
way-clipboard = Буфер обмена
way-extension = Расширение браузера
way-page = Ссылка на странице
way-scheme = Ссылка viareto:
way-automation = Автоматизация
way-command = Командная строка

## The lines of the two lists. $number: the place in the list.

condition-number = Условие { $number }
condition-kind = Тип условия { $number }
condition-value = Значение условия { $number }
exception-number = Исключение { $number }
exception-kind = Тип исключения { $number }
exception-value = Значение исключения { $number }

## Below the list: what each kind of condition in it means.

# $kind: such as condition-domain. $text: such as condition-domain-means.
condition-means = { $kind } — { $text }
# $key: the key for the alternative browser.
condition-means-keys = В момент нажатия ссылки должны быть нажаты только указанные клавиши. Клавиши { $key } нет в списке, так как она открывает альтернативный браузер.

## What the test says about a link that the rule matches. $value: what fitted.

rule-hit-domain = Правило сработало по домену { $value }.
rule-hit-hostname = Правило сработало по имени узла { $value }.
rule-hit-site = Правило сработало по сайту { $value }.
rule-hit-prefix = Правило сработало по началу ссылки «{ $value }».
rule-hit-contains = Правило сработало по тексту «{ $value }».
rule-hit-parameter = Правило сработало по параметру { $value }.
rule-hit-regex = Правило сработало по выражению { $value }.
rule-hit-keys = Правило сработало по нажатым клавишам ({ $value }).
rule-hit-channel = Правило сработало по способу получения ссылки ({ $value }).
rule-hit-title = Правило сработало по заголовку окна «{ $value }».
rule-hit-unknown = Правило сработало по значению «{ $value }».
# Follows the reason why a rule never matches. $text: a corrected condition.
rule-doubt-instead = Вместо этого Viareto может использовать «{ $text }».

## The page Rules
# The kind of a file in the panel that opens one.
import-kind = Правила Viareto и других программ для открытия ссылок
# The name of a list, for a screen reader.
import-refused = Правила, которые нельзя использовать
# The name of the list, for a screen reader.
rules = Правила
# The list is empty.
rules-none = Все ссылки открываются в основном браузере. Чтобы открывать некоторые из них в другом месте, добавьте правило.
# Makes a second rule with the same content.
duplicate = Дублировать
# Other words that find the list.
rules-search = условие, совпадение, домен, порядок
# The label of the buttons that follow.
rules-all = Все правила
# Writes the rules into a file.
rules-export = Экспортировать…
# Asks before it removes the rules.
rules-remove-all = Удалить все…
# Other words that find these buttons.
rules-all-search = файл, резервная копия, поделиться
# The name of a check mark, for a screen reader. $rule: the name of the rule.
rule-use = Использовать правило «{ $rule }»
# In the line of a rule.
rule-needs-titles = Пока правило не срабатывает. Viareto нужно разрешение на чтение заголовков окон. Запросить его можно в редакторе правила.
# In the line of a rule: no key is held during the click.
rule-line-no-key = без клавиш
# The kind of a file.
rules-kind = Правила Viareto
# The title of a panel that chooses a file. Finicky, Browsers and Browser
# Picker are other programs.
import-choose = Выберите файл правил или настройки Finicky, Browsers либо Browser Picker. Перед добавлением можно просмотреть правила.
# A button.
open = Открыть
# The title of a panel that asks where the file goes.
export-choose = В файл войдут все правила.
# A button.
export = Экспортировать

## Where a link comes from, in the line of a rule: "example.com from a file"
rule-line-click = при нажатии в приложении
rule-line-file = из файла
rule-line-handoff = с другого устройства
rule-line-airdrop = по AirDrop
rule-line-share = из меню «Поделиться»
rule-line-services = из меню «Службы»
rule-line-clipboard = из буфера обмена
rule-line-extension = из расширения браузера
rule-line-page = со страницы
rule-line-scheme = через ссылку viareto:
rule-line-automation = из автоматизации
rule-line-command = из командной строки

## What a file with rules holds, before anything of it is added
# The name of a list, for a screen reader.
import-new = Новые правила
# The list is empty.
import-new-none = Все правила из файла уже есть в списке или недоступны.
# The title above the list.
import-new-title = Новые правила
# Below the list.
import-new-note = Новые правила добавятся в конец списка. Ваши правила продолжат срабатывать первыми.
# The title above the list of the rules that cannot be used.
import-refused-title = Пропущено
# The label of a list of names.
import-modes = Новые режимы
# Below the names.
import-modes-help = Правила из файла действуют только в этих режимах. Пока вы не выберете другие браузеры, будут использоваться браузеры режима по умолчанию.
# The label of a number: rules of the file that the user has already.
import-known = Уже есть
# $system: Windows, Linux or macOS.
import-platform = Система, в которой создан файл, — { $system }
# Below that.
import-platform-text = В ней браузеры и приложения называются иначе. Проверьте, где новые правила откроют ссылки.
# The title of the sheet.
import-title = Импорт правил
# The title of the sheet. $program: another link router.
import-title-from = Импорт из { $program }
# In place of the name of a rule: a remark about everything.
import-whole = Весь файл
# The title of a list. Each line says what works in another way than in the
# other program.
import-different = Отличия в Viareto
# A switch: takes this over as the primary browser.
import-primary-ask = Спрашивать для всех остальных ссылок
# A switch: takes this browser over as the primary one. $browser: its name.
import-primary = Открывать все остальные ссылки в { $browser }
# Below the switch. $program: another link router.
import-primary-help = Так настроено приложение { $program }.
# Below the switch. $browser: the primary browser of today.
import-primary-now = Сейчас они открываются в { $browser }.
# A switch.
import-list = Перенести список браузеров
# Below the switch.
import-list-help = Порядок браузеров в окне выбора и меню, а также сведения о скрытых браузерах.

## Destinations
# The title of a message. The reason follows.
app-not-usable = Это приложение нельзя использовать
# The picker opens for each link.
target-ask = Всегда спрашивать
# The rule has none on this system.
target-absent = Назначение ещё не задано
# Below that.
target-absent-text = Это правило из другой системы. Выберите, где открывать его ссылки на этом компьютере.
# In the middle of a sentence. $name: a program or a shortcut.
target-automation = автоматизация «{ $name }»
# Below the name of the automation.
target-automation-off = Viareto не запустит её без вашего разрешения в редакторе правила.
# $why: the reason, as a part of a sentence.
target-last-used-unknown = Не удалось определить последний использованный браузер, так как { $why }.
# $name: a browser or an app.
target-missing = { $name } (не установлен)
# Opens a panel that chooses an app.
target-other-app = Другое приложение…
# The button of a panel that chooses a file or an app.
choose-now = Выбрать
# $name: an app like Viareto.
target-router = Приложение { $name } перенаправляет ссылки. Если отправить ссылку туда, она вернётся обратно.

## One of several browsers
# A choice.
several-running = Запущенный браузер
# A choice.
several-last-used = Последний использованный браузер
# A choice: the picker with a few browsers.
several-shortlist = Выбирать из короткого списка
# In the middle of a sentence.
several-running-phrase = запущенный браузер
# In the middle of a sentence.
several-last-used-phrase = последний использованный браузер
# In the middle of a sentence.
several-shortlist-phrase = короткий список в окне выбора
# In the line of a browser.
several-missing = Этого браузера нет на компьютере, поэтому он пропускается.
# The list is empty.
several-none-shortlist = Добавьте браузеры для окна выбора.
# The list is empty.
several-none = Пока вы не добавите браузер, учитываются все видимые браузеры.
# Below the list.
several-running-help = Ссылка откроется в первом браузере из списка, у которого есть окно.
# Below the list.
several-last-used-help = Ссылка откроется в браузере, которым вы пользовались последним.
# Below the list.
several-shortlist-help = В окне выбора будут только эти браузеры. Если на компьютере есть лишь один из них, ссылка сразу откроется в нём.
# Other words that find the list.
several-search = порядок, профиль
# The list has nothing, and it cannot be saved like this.
several-empty = Добавьте в короткий список хотя бы один браузер.
# A choice that puts a browser into the list.
several-add = Добавить браузер
# A choice.
several-otherwise-first = Первый видимый браузер
# A choice.
several-otherwise-primary = Основной браузер
# A choice: the browser for a link that none of the list gets.
several-otherwise = В остальных случаях
# Below that choice.
several-otherwise-running = Откроет ссылку, если ни у одного браузера из списка нет окна.
# Below that choice.
several-otherwise-last-used = Откроет ссылку, если с момента запуска Viareto вы не пользовались ни одним из этих браузеров.
# Below that choice.
several-otherwise-shortlist = Откроет ссылку, если на компьютере нет ни одного браузера из списка.
# Other words that find this row.
several-otherwise-search = запасной, иначе, резервный

## The window with a destination for each waiting link
# A choice for a link: it goes on waiting.
each-later = Позже
# A choice for a link, and a button: it does not open.
discard = Отбросить
# The links have different choices.
each-mixed = Разные назначения
# The title of the window.
each-title = Очередь ссылок
# One choice for all links.
each-all = Все ссылки
# Below that choice.
each-all-help = Затем выберите другое назначение для отдельных ссылок.

## A rule that runs a program or a shortcut
# A switch.
automation-allow = Разрешить запуск из этого правила
# $name: a shortcut of the user that is not there.
automation-gone = { $name } (не найдено)
# A choice. A shortcut of Apple's Shortcuts app.
automation-shortcut = Быстрая команда
# Below that choice.
automation-shortcut-help = Быстрая команда получит файл со сведениями о ссылке. В случае ошибки ссылка откроется в основном браузере.
# Nothing is chosen.
automation-shortcut-missing = Выберите быструю команду.
# The label of a problem. The reason follows.
automation-list-failed = Не удалось получить список быстрых команд
# The label of a text.
automation-list-empty = У вас нет быстрых команд
# Below that.
automation-list-empty-text = Создайте команду в приложении «Быстрые команды».
# The label of a warning.
automation-gone-label = Нет быстрой команды с таким названием
# Below that.
automation-gone-text = Пока она не появится, ссылка будет открываться в основном браузере.
# A field for the path of a program.
automation-program = Программа
# Below the field.
automation-program-help = У программы есть минута. Если она не успеет или завершится с ошибкой, ссылка откроется в основном браузере.
# The field is empty.
automation-program-missing = Введите путь к программе.
# A field with several lines.
automation-arguments = Аргументы

## The page Modes, and the editor of a mode
# In the middle of a sentence: the window that asks where a link opens.
picker-phrase = окно выбора
# The text of a notice after the mode has changed.
mode-notice-asks = Для ссылок без подходящего правила Viareto спросит, где их открыть.
# The name and the title of the list of the modes.
modes = Режимы
# The list is empty.
modes-none = Для каждого режима, например «Работа» или «Личное», можно выбрать свои браузеры. Правила можно ограничить отдельными режимами.
# Other words that find the list.
modes-search = работа, личное, расписание, время, профиль, фокусирование
# A choice: which mode decides at the moment.
mode-now = Текущий режим
# Other words that find this row.
mode-now-search = переключить, активный, текущий
# Help under the choice of mode. $time is when the next mode ($next) starts.
mode-chosen = Выбран вручную до { $time }, затем «{ $next }».
mode-schedule-until = По расписанию до { $time }, затем «{ $next }».
mode-scheduled = По расписанию.
# The operating system's Focus keeps the mode in force.
mode-focus = Пока включено фокусирование.
# The label of the times at which a mode is in force by itself.
mode-schedule = Расписание
# No day is chosen.
days-never = Никогда
# The field is empty.
mode-name-missing = Введите название режима.
# The field has a name that is there already.
mode-name-taken = Режим с таким названием уже есть.
# An example in the empty field.
mode-name-example = Работа
# Below the choice of the alternative browser of a mode.
mode-alternative-help = Открывает ссылку, пока вы удерживаете соответствующую клавишу.
# Adds days with a beginning and an end.
mode-time-add = Добавить интервал
# The label of the button when there is a time already.
mode-time-more = Другой интервал
# Below the button.
mode-schedule-help = В это время режим включается автоматически, если вы не выберете другой.
# A switch. A focus session is a feature of Windows.
mode-focus-session = Включать во время сеанса фокусировки
# Below the switch.
mode-focus-session-help = Сеанс фокусировки Windows из приложения «Часы» или календаря.
# The title of the sheet.
mode-new = Новый режим
# The title of the sheet.
mode-edit = Изменить режим
# A choice: the user picks each day.
days-some = Выбранные дни
# A choice.
days = Дни
# No day is chosen.
days-missing = Выберите день.
# A time of day: the beginning.
time-from = С
# Below the end, which is after midnight.
time-next-day = На следующий день.
# The label of the button "Remove" for one time.
mode-time-this = Этот интервал
# Below the list of the modes in the editor of a rule.
rule-modes-note = Правило действует только в отмеченных режимах.

## Parts of the lists and the lines above

# Between the parts of a list: "a, b".
list-comma = ,{" "}
# Between the last two parts of a list: "a and b".
list-and = {" "}и{" "}
# Below the list of the rules. Option and Alt are keys.
rules-note-option = Срабатывает первое подходящее правило. Чтобы изменить порядок, перетащите правило или нажмите Option и клавишу со стрелкой.
rules-note-alt = Срабатывает первое подходящее правило. Чтобы изменить порядок, перетащите правило или нажмите Alt и клавишу со стрелкой.
# Follows the text above. $count (number): how many. $name: an organization.
rules-managed = { $count ->
    [0] {""}
    [1] Перед вашими правилами действует одно правило под управлением { $name }.
   *[other] Перед вашими правилами действуют правила под управлением { $name } ({ $count }).
}

## The line of a rule: "wiki.example from Slack with Shift held, with
## exceptions → Chrome, with a script, only in Work".

# $count (number): values that have no room in the line.
rule-line-more = ещё { $count }
# Between values that are all needed.
rule-line-and = {" "}и{" "}
# Between conditions when one of them is enough.
rule-line-or = {" "}или{" "}
# $apps: the names of the apps that the click comes from.
rule-line-apps = из { $apps }
# $keys: such as "Shift and Alt".
rule-line-keys = при нажатии { $keys }
# $titles: titles of windows, each in quotes.
rule-line-titles = в окне { $titles }
# $title is a window title as the user typed it.
rule-line-title = «{ $title }»
# $conditions describes the match. $destination says where the link goes.
# $exceptions, $script and $limited are true or false. A limited rule applies
# only in the modes named in $modes.
rule-line = { $conditions }{ $exceptions ->
    [true] , с исключениями
   *[false] { "" }
    } → { $destination }{ $script ->
    [true] , со скриптом
   *[false] { "" }
    }{ $limited ->
    [true] , только в режимах { $modes }
   *[false] { "" }
}

## What a file with rules holds. $count is a number.

# The last line of a list that has no room for all.
import-more = и ещё { $count }
import-count = { $count ->
    [one] { $count } правило
    [few] { $count } правила
   *[other] { $count } правил
}
# The button that adds them.
import-add = { $count ->
    [one] Добавить { $count } правило
    [few] Добавить { $count } правила
   *[other] Добавить { $count } правил
}
# In the line of a rule that is added and switched off, with the reason.
import-off-automation = Правило запускает действие на компьютере и будет добавлено в выключенном состоянии.
import-off-arguments = Правило запускает браузер с дополнительными аргументами и будет добавлено в выключенном состоянии.
import-off-version = Эта версия не поддерживает одно из условий правила. Оно будет добавлено в выключенном состоянии.

## The buttons of the window with the waiting links. The numbers say how many
## links open and how many are discarded.

open-links = { $count ->
    [one] Открыть { $count } ссылку
    [few] Открыть { $count } ссылки
   *[other] Открыть { $count } ссылок
}
discard-links = { $count ->
    [one] Отбросить { $count } ссылку
    [few] Отбросить { $count } ссылки
   *[other] Отбросить { $count } ссылок
}
open-and-discard = Открыть { $opened }, отбросить { $discarded }

## A rule from a file that runs something. Viareto asks before it does.

automation-consent-shortcut = Это правило загружено из файла. Проверьте быструю команду, прежде чем разрешить её запуск. После сохранения правило включится.
# $count (number): how many arguments the program gets.
automation-consent = Это правило загружено из файла. { $count ->
    [0] Проверьте программу, прежде чем разрешить её запуск. Аргументы не передаются.
    [1] Проверьте программу и её аргумент, прежде чем разрешить запуск.
   *[other] Прежде чем разрешить запуск, проверьте программу и все её аргументы ({ $count }).
    } После сохранения правило включится.
# $file: a sign such as {file}, which stays as it is.
automation-arguments-help = По одному на строку. На место { $file } подставляется путь к файлу со сведениями о ссылке.

## Modes. $browser: a browser, or one of the texts whose names end in -phrase.

# On the page Browsers, after the text about the primary browser. $time:
# "18:00" or "Monday 09:00".
mode-instead-until = До { $time } это { $browser }.
mode-instead-focus = До окончания фокусирования это { $browser }.
# $mode: the name of the mode.
mode-instead = Сейчас действует режим «{ $mode }», в нём это { $browser }.
# The text of a notice after the mode has changed.
mode-notice-opens = Ссылки без подходящего правила открываются в { $browser }.
# Below the list of the modes. $mode: the name of the mode that is always there.
modes-note-option = Режим «{ $mode }» доступен всегда и использует браузеры со страницы «Браузеры». Если расписания пересекаются, действует режим выше в списке. Перетащите режим или нажмите Option и клавишу со стрелкой, чтобы изменить порядок.
modes-note-alt = Режим «{ $mode }» доступен всегда и использует браузеры со страницы «Браузеры». Если расписания пересекаются, действует режим выше в списке. Перетащите режим или нажмите Alt и клавишу со стрелкой, чтобы изменить порядок.
# A choice: the browser is that of the mode $mode.
mode-same = Как в режиме «{ $mode }»
# $days: "Monday to Friday". $from and $to: times of day.
mode-period = { $days }, с { $from } до { $to }
days-work = С понедельника по пятницу
days-weekend = Суббота и воскресенье
days-all = Каждый день
# A time of day: the end.
time-to = До
mode-delete-title = Удалить режим «{ $mode }»?
# One name in a list of modes to delete.
mode-delete-name = «{ $mode }»
# $modes: the names, with list-and between them.
mode-delete-title-many = Удалить режимы { $modes }?
# $count (number): the rules that are limited to the mode.
mode-delete-text = { $count ->
    [one] Только в этом режиме действует { $count } правило.
    [few] Только в этом режиме действуют { $count } правила.
   *[other] Только в этом режиме действует { $count } правил.
    } Все оставленные правила будут действовать во всех режимах.
mode-delete-text-many = { $count ->
    [one] Только в этих режимах действует { $count } правило.
    [few] Только в этих режимах действуют { $count } правила.
   *[other] Только в этих режимах действует { $count } правил.
    } Все оставленные правила будут действовать во всех режимах.
mode-delete-keep = { $count ->
    [1] Оставить правило
   *[other] Оставить правила
}
mode-delete-too = { $count ->
    [1] Удалить и его
   *[other] Удалить и их
}

# What the kind of condition "Regular expression" means. $example: one.
condition-regex-means = Выражение { $example } находит страницу с номером. Регистр букв учитывается, если в начале выражения нет (?i).

## Destinations and rule tests

# Options in the list of destinations. Shortcut is the Apple app action.
target-shortcut = Быстрая команда
target-program = Программа
# An item in the list of ways a link can arrive.
way-file = Файл
way-airdrop = AirDrop
# Explanation when a rule test has no source app.
sample-source = это проверка
# The name suggested for an exported file, without the extension.
export-filename = Правила
# $day is the name of a weekday and $time is a local time.
mode-day-time = { $day } { $time }
# Names of weekdays in the schedule.
day-monday = Понедельник
day-tuesday = Вторник
day-wednesday = Среда
day-thursday = Четверг
day-friday = Пятница
day-saturday = Суббота
day-sunday = Воскресенье
