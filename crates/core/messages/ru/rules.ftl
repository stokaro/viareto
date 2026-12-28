### Checking a rule or a file of rules

## In the rule editor

# Suggested name of a copy of the rule called $name.
rule-copy = { $name } (копия)
rule-no-name = у правила нет названия
rule-no-condition = у правила нет условий. Добавьте условие для ссылки или укажите приложение-источник
# $matcher is the position of the condition, starting at one.
rule-no-value = у условия { $matcher } нет значения
# $matcher and $value are positions, starting at one. $why explains the problem.
rule-bad-value = условие { $matcher }, значение { $value } — { $why }
# $kind is the key used in the rule file.
rule-unknown-matcher = тип { $kind } у условия { $matcher } не поддерживается в этой версии
# $join is the key used in the rule file.
rule-unknown-join = эта версия не поддерживает способ объединения условий «{ $join }»
rule-exception = в исключениях — { $problem }
rule-unknown-target = эта версия не поддерживает назначение правила
rule-missing-target = для правила ещё не задано назначение в этой системе
rule-no-automation = в правиле не указано, какую автоматизацию запустить

## An invalid value in a condition. $text and $kind include the quotes.

pattern-host = { $text } не является именем узла
pattern-empty = пустой текст
# Keep none as written. $names lists the English key names accepted in the rule.
pattern-keys = в { $text } не указаны клавиши. Введите none или соедините знаком плюса клавиши из списка { $names }
pattern-channel = ссылки не могут поступать способом «{ $text }»
pattern-unknown = неизвестный тип условия { $kind }
pattern-site = { $text } не является именем
# $name is a site name.
pattern-site-example = укажите имя без окончания, например { $name }
pattern-too-large = выражение слишком большое

## Why a rule did not match

miss-unread = заголовок окна не проверялся
miss-disabled = правило выключено
miss-mode = правило действует в другом режиме
miss-channel = ссылка поступила другим способом
miss-link = ссылка не подошла ни под одно условие
miss-parameter = в ссылке нет параметра с таким значением
miss-app = ссылку открыли в другом приложении
miss-unknown = приложение-источник неизвестно
miss-guess = источник определён предположительно, а правилу нужно точное совпадение
miss-keys = были нажаты другие клавиши
miss-title = у окна другой заголовок
miss-nothing = не выполнено ни одно условие
miss-exception = сработало исключение из правила
# $why is the problem with the rule.
miss-broken = правило нельзя применить ({ $why })
# $why comes from the system.
miss-keys-unknown = неизвестно, какие клавиши были нажаты ({ $why })
miss-title-unknown = заголовок окна неизвестен ({ $why })

## A condition on a query parameter

pattern-parameter-missing = нет имени параметра
# Keep account=work as an example.
pattern-parameter-one = укажите один параметр, например account=work
# $name includes the quotes.
pattern-parameter-name = { $name } не является именем параметра

## Conditions that can never match

# Keep https:// and www. as written.
never-start = при сравнении ссылок начальные https:// и www. пропускаются
never-contradiction = два условия исключают друг друга
never-excepted = исключение охватывает все ссылки этого правила
never-mode = указанного в правиле режима нет
never-airdrop = ссылку из AirDrop отправляет не приложение
never-handoff = ссылку из Handoff отправляет не приложение
never-clipboard = у ссылки из буфера обмена нет приложения-источника
# $key is the name of a modifier key.
never-key = клавиша { $key } открывает альтернативный браузер до проверки правил
# $name is a query parameter.
never-removed = параметр { $name } служит для отслеживания. Viareto удаляет его до проверки правил

## A warning in the rule editor. $why is an explanation. $name is a rule name.

review-no-match = Ни одна ссылка не подойдёт, так как { $why }.
review-value = Ни одна ссылка не выполнит это условие, так как { $why }.
# Keep https:// and www. as written.
review-inside = При сравнении ссылок начальные https:// и www. пропускаются, поэтому условие найдёт только адрес внутри другой ссылки.
review-hidden = Правило «{ $name }» стоит выше и перехватывает все ссылки этого правила.
review-equal = Правило «{ $name }» делает то же самое и стоит выше.
# $domain is an ending such as co.uk.
review-suffix = Окончание «{ $domain }» может быть общим для многих сайтов. Правило охватит их все.
# $text is the text to find in a link.
review-short = Короткий фрагмент «{ $text }» встречается во многих ссылках.

## Importing a file of rules

# $size is the limit in megabytes.
file-too-large = Размер файла превышает { $size } МБ.
# $why comes from the JSON reader.
file-not-json = Не удалось прочитать файл ({ $why }).
file-not-rules = В файле нет правил Viareto.
# $version is a file format number.
file-newer = Для файла формата { $version } нужна более новая версия Viareto.
# $count exceeds the limit of $most_rules.
file-too-many = Правил в файле — { $count }. Ограничение на один файл — { $most_rules }.
# A rule without a name. $number counts from one.
file-rule-number = Правило { $number }
file-no-mode = в файле не указан режим
# Between two problems in a list. Include the space.
list-semicolon = ;{" "}

## The sender asked for a destination by name. $name is an app or profile name. $browser is the name of a browser.

named-unknown = среди установленных браузеров и приложений, которые открывают ссылки, нет «{ $name }»
named-several = у нескольких браузеров или приложений одно название «{ $name }». Укажите идентификатор нужного
named-no-profile = в { $browser } нет профиля «{ $name }»
named-many-profiles = в { $browser } несколько профилей с названием «{ $name }». Укажите идентификатор нужного
named-profiles-unknown = не удалось прочитать профили { $browser }
# $app is an app name. $why explains why it cannot open links.
named-cannot-open = не удалось открыть ссылку в { $app } ({ $why })
named-not-browser = у этого приложения нет профилей и приватных окон, поскольку это не браузер
