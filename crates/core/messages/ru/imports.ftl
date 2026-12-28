### Reading rules from other link routers

## Notes and refusals about the file

# $size is the limit in megabytes.
read-too-large = размер файла превышает { $size } МБ
# $count exceeds the limit of $most_rules.
read-too-many = правил в файле — { $count }, ограничение на один файл — { $most_rules }
read-off = Правило выключено.
# An app whose name is unknown.
read-unnamed = приложение
# Suggested rule name. $first is the first condition, with $more others.
read-more = { $first } и ещё { $more }
# Suggested rule name. $app is an app name.
read-app = Ссылки из { $app }
read-no-condition = нет условий
# $why is the reason.
read-lost = Одно из условий не перенесено ({ $why }).
# Adds the final punctuation to the reason.
read-reason = { $why }.
# $name is another link router. $why is a complete sentence.
read-primary = Не удалось перенести браузер по умолчанию из { $name } ({ $why })

## The settings of Browser Picker

read-picker-settings = это не настройки Browser Picker
read-picker-order = Browser Picker выбирает правило с самым длинным совпадением. У регулярного выражения нет фиксированной длины, поэтому проверьте порядок этих правил.
# $name is an app name.
read-picker-source = Правило для ссылок из { $name }. Если оно не срабатывает, выберите приложение ещё раз в редакторе.
read-no-browser = браузер не указан
# Browsers is the name of the app.
read-browsers-settings = это не настройки Browsers

## Finding the problem in a file. $first, $last and $line are line numbers.

read-line = строка { $first }
read-lines = строки { $first }–{ $last }
read-bracket = в строке { $line } открыта скобка без пары
read-comment = не завершён комментарий, начатый в строке { $first }
read-text = не закрыта строка текста, начатая в строке { $first }
read-expression = не завершено выражение, начатое в строке { $first }
read-no-export = конфигурация не экспортируется

## Settings of Finicky. $place is a line number or range of lines.
## $number is a position, starting at one. $source is a regular expression.

finicky-not-readable = чтобы прочитать конфигурацию, нужно выполнить её код. Viareto этого не делает
finicky-not-finicky = это не конфигурация Finicky
finicky-changes = здесь меняется ссылка. В Viareto для этого нужен скрипт в правиле, а последующие правила видят исходную ссылку
finicky-code-list = список задаётся кодом, который Viareto не выполняет
finicky-incomplete = не задано условие или не указан браузер
finicky-code-rule = правило задано кодом, который Viareto не выполняет
finicky-changed = Finicky также изменяет ссылку. В Viareto это правило оставляет её без изменений.
finicky-host-expression = выражение /{ $source }/ проверяет только имя узла, а выражение Viareto — всю ссылку
finicky-nothing = в этом случае Finicky ничего не открывает, а Viareto откроет ссылку
finicky-several = указано несколько браузеров
finicky-rewrite = Преобразование { $number } ({ $place })
finicky-rule = Правило { $number } ({ $place })
# $name is the key used in the file.
finicky-list = { $name } ({ $place })
finicky-match-function = условие в { $place } задано функцией
finicky-match-code = условие в { $place } задано кодом
finicky-host-code = имя узла в { $place } задано кодом
finicky-browser-function = браузер в { $place } задан функцией
finicky-browser-code = браузер в { $place } задан кодом
finicky-no-name = у браузера нет названия

## The requested browser. $browser is its name. $text comes from the file.

# Two complete sentences, the earlier $first and the new $why.
read-both = { $first } { $why }
# $place is the line or lines.
read-code-argument = Аргумент в { $place } задан кодом.
read-confirm = Браузер запускается с аргументами «{ $text }». Чтобы их использовать, разрешите их в редакторе.
read-no-arguments = Браузер получал аргументы «{ $text }», но Viareto не может передать их в { $browser }.
read-no-private = Viareto не может открыть приватное окно { $browser }.
read-no-profile = В { $browser } на этом компьютере нет профиля «{ $text }».
# $name is a Firefox container.
read-container = Здесь Viareto не может открыть контейнер «{ $name }» в { $browser }. Для этого нужно расширение браузера.
read-not-found = На этом компьютере нет «{ $text }».

## Converting a condition. $pattern, $host, $text and $scheme come from the file.

read-pattern = В Viareto нет условия, аналогичного «{ $pattern }». Вместо него используется регулярное выражение.
read-domain = Условие охватывает поддомены { $host }. В Viareto оно охватит и сам { $host }.
read-scheme = условие для ссылок со схемой «{ $scheme }:», а Viareto получает только веб-ссылки
read-empty = пустой шаблон
# Keep the asterisk as written.
read-no-scheme = в шаблоне нет ни схемы, ни символа *. Finicky сравнивает такие шаблоны с полной ссылкой, поэтому совпадений не было
read-every-link = шаблон подходит для любой ссылки, а правилу нужно условие
read-no-host = имя узла не указано
read-port = Browsers сравнивает имя узла без порта, поэтому совпадений не было
read-unclosed-bracket = скобка [ не закрыта
# Keep the opening brace as written.
read-unclosed-brace = скобка { "{" } не закрыта
# Keep the backslash as written.
read-backslash = в конце стоит знак \

## The meaning of an expression. $source is a regular expression. $text is the original pattern.

read-part-scheme = выражение /{ $source }/ начинается с части схемы, которую Viareto не может пропустить
read-only-scheme = выражение /{ $source }/ проверяет только схему
read-looks-at-scheme = выражение /{ $source }/ проверяет схему, а Viareto сравнивает ссылки без неё
read-starts-after = Viareto сравнивает ссылки без схемы и www., поэтому выражение начинается после них.
read-not-host = «{ $text }» не является именем узла
read-impossible = ни одна ссылка не начинается с «{ $text }»
read-new-start = Viareto сравнивает ссылки без схемы, поэтому адрес теперь начинается с «{ $text }».
read-whole-scheme = «{ $text }» относится только к схеме
