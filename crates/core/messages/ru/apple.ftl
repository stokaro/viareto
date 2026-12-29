### Texts read by macOS outside Viareto. The bundle build writes the native strings tables.

## The two entries in the system Services menu. macOS also shows each explanation.
mac-service-open = Открыть ссылки с помощью Viareto
mac-service-open-help = Открывает все ссылки в выделенном фрагменте по вашим правилам.
mac-service-choose = Выбрать браузер для ссылок в Viareto…
mac-service-choose-help = Предлагает выбрать, где открыть ссылки из выделенного фрагмента.

## Action names and descriptions in the Shortcuts app.
intent-open = Открыть ссылки в браузере
intent-open-help = Открывает ссылки в выбранном браузере, профиле или приватном окне. Правила Viareto не применяются.
intent-background = В фоновом режиме
intent-background-help = Оставляет текущее окно на переднем плане.
intent-get-primary = Получить основной браузер
intent-get-primary-help = Показывает, где открываются ссылки, для которых нет подходящего правила Viareto.
intent-set-primary = Сменить основной браузер
intent-set-primary-help = Задаёт, где открывать ссылки, для которых нет подходящего правила Viareto.
intent-get-alternative = Получить альтернативный браузер
intent-get-alternative-help = Показывает, где открываются ссылки при нажатой клавише альтернативного браузера Viareto.
intent-set-alternative = Сменить альтернативный браузер
intent-set-alternative-help = Задаёт, где открывать ссылки при нажатой клавише альтернативного браузера Viareto.
intent-start-primary = Запустить основной браузер
intent-start-primary-help = Запускает основной браузер, не открывая ссылку.
intent-start-alternative = Запустить альтернативный браузер
intent-start-alternative-help = Запускает альтернативный браузер, не открывая ссылку.
intent-start = Запустить браузер или профиль
intent-start-help = Запускает браузер, один из его профилей или приватное окно, не открывая ссылку.
intent-clean = Удалить из ссылок параметры отслеживания
intent-clean-help = Удаляет из ссылок параметры, которые служат только для отслеживания. Остальные ссылки не меняются.
intent-read = Прочитать файл из правила
intent-read-help = Когда правило Viareto запускает быструю команду, она получает файл. Это действие извлекает из него ссылку, название приложения, в котором по ней перешли, и другие сведения.

## Action summaries. Each value is an editable field in Shortcuts.
## $links is a list of URLs, $browser is a destination, $file is an input file.
intent-open-summary = Открыть { $links } в { $browser }
intent-primary-summary = Назначить { $browser } основным браузером
intent-alternative-summary = Назначить { $browser } альтернативным браузером
intent-start-summary = Запустить { $browser }
intent-clean-summary = Удалить параметры отслеживания из { $links }
intent-read-summary = Прочитать { $file } из правила

## Browser choices, parameters and fields of the link returned to Shortcuts.
intent-browser = Браузер
intent-hidden = Скрытые в окне выбора
intent-picker = Спросить в окне выбора
intent-name = Название
intent-id = Идентификатор
intent-link = Ссылка
intent-links = Ссылки
intent-arrived = Исходная ссылка
intent-context = Ссылка из правила
intent-file = Файл
intent-date = Дата
intent-way = Способ получения
intent-source = Приложение-источник
intent-source-id = Идентификатор приложения-источника
intent-keys = Зажатые клавиши
intent-rule = Правило

## Focus filter and the names of its selected fields.
intent-focus = Сменить основной браузер или режим
intent-focus-help = Пока действует фокусирование, Viareto открывает ссылки без подходящего правила в выбранном браузере или использует выбранный режим. Затем восстанавливает прежние браузер и режим.
intent-primary = Основной браузер
intent-mode = Режим
intent-primary-or-mode = Основной браузер или режим
intent-primary-and-mode = Основной браузер и режим

## An action in Shortcuts could not finish. $reason is a system error.
intent-primary-unset = Основной браузер ещё не выбран.
intent-alternative-unset = Альтернативный браузер ещё не выбран.
intent-primary-unsupported = Действие не может использовать выбранный основной браузер.
intent-alternative-unsupported = Действие не может использовать выбранный альтернативный браузер.
intent-no-link = Нет ссылок для открытия.
intent-failed = Viareto не удалось выполнить действие.
intent-no-start = Не удаётся запустить Viareto.
intent-no-home = Не удалось найти домашнюю папку.
intent-long-home = Слишком длинный путь к домашней папке.
intent-unknown = Запущенная версия Viareto не поддерживает это действие. Перезапустите Viareto.
intent-no-answer = Viareto не отвечает.
intent-cannot-connect = Не удалось связаться с Viareto. { $reason }

## В песочнице доступны только обычные окна браузеров.
intent-sandbox-open-help = Открывает ссылки в выбранном браузере без применения правил Viareto.
intent-sandbox-start = Запустить браузер
intent-sandbox-start-help = Запускает выбранный браузер, не открывая ссылку.
intent-sandbox-read-help = Извлекает ссылку, название приложения и другие сведения из файла, переданного в «Быстрые команды». В этой версии правила не могут запускать быстрые команды.
