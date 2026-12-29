### The diagnostic checks and the test link

## Names of the checks in the settings

check-title-settings = Файл настроек
check-title-registration = Регистрация в системе
check-title-default-browser = Браузер по умолчанию
check-title-application = Работа приложения
check-title-login = Запуск при входе
check-title-browsers = Браузеры
check-title-browser-file = Ваш файл браузеров
check-title-folder = Папка с настройками
check-title-managed = Настройки организации
check-title-extension = Расширение браузера
check-title-profiles = Профили браузеров
check-title-workspaces = Рабочие пространства Slack
check-title-rules = Правила
check-title-source-app = Приложение-источник
check-title-held-keys = Нажатые клавиши
check-title-window-titles = Заголовки окон
check-title-picker = Окно выбора
check-title-own-links = Расширение браузера и другие программы
check-title-clipboard = Скопированные ссылки
check-title-office-links = Ссылки в Outlook и Teams
check-title-test-link = Тестовая ссылка

## Can Viareto read the settings?

check-settings-new = Вы ещё не меняли настройки. Используются значения по умолчанию.
check-settings-ok = Ваши настройки и правила доступны для чтения.
check-settings-newer = Настройки записаны более новой версией Viareto. Эта версия использует знакомые ей параметры и ничего не меняет. Обновите Viareto.
# $error is the system message.
check-settings-read = Правила не работают, так как не удалось прочитать настройки ({ $error }).
# $problems lists the parts that could not be read.
check-settings-damaged = Не удалось прочитать часть настроек ({ $problems }). Для них используются значения по умолчанию.

## Does the system know Viareto? $why is the explanation.

check-registration-ok = Система знает, что Viareto открывает ссылки.
check-registration-broken = Viareto зарегистрировано в системе, но при нажатии ссылки может не запуститься ({ $why }).
check-registration-missing = Система не знает, что Viareto открывает ссылки.
# $problem explains why a link does not reach Viareto on macOS.
check-put-in-applications = { $problem } Переместите Viareto в папку «Программы» и откройте его оттуда.
check-no-answer = Система не ответила ({ $why }).

## The default browser and the running application. $why comes from the system.

check-default-ok = Ссылки, которые вы нажимаете в других приложениях, поступают в Viareto.
check-running = Viareto работает и принимает ссылки.
check-not-running = Сейчас Viareto не запущено. Оно откроется при следующем нажатии ссылки.
check-silent = Viareto запущено, но не принимает ссылки ({ $why }). Они открываются в обход Viareto, без окна выбора. Завершите Viareto и запустите снова.

## Start at login

check-login-on = Viareto запускается при входе в систему, поэтому первая ссылка открывается без задержки.
check-login-off = Запуск при входе выключен. Первая ссылка после входа в систему откроется с небольшой задержкой.
check-login-mac = macOS не запускает Viareto. Включите его в системных настройках в разделе «Основные» → «Объекты входа».
check-login-windows = Windows не запускает Viareto. Включите его в разделе «Параметры» → «Приложения» → «Автозагрузка».
check-login-linux = Запуск Viareto отключён в настройках рабочей среды.
# $why is the reason.
check-login-missing = Здесь Viareto не может запускаться при входе в систему ({ $why }).

## The browsers found and the ones used by the settings

# $error comes from the system.
check-browsers-failed = Не удалось получить список браузеров ({ $error }).
check-browsers-none = На этом компьютере не найдено ни одного браузера. Открывать ссылки негде.
# The primary browser, as part of the list of missing browsers below.
check-primary = основной
# The alternative browser, as part of the same list.
check-alternative = альтернативный
# $name is the name of a mode.
check-primary-mode = основной («{ $name }»)
# $name is the name of a mode.
check-alternative-mode = альтернативный («{ $name }»)
# $count is the number of missing browsers. $roles is a list such as "primary and alternative".
check-browsers-gone = { $count ->
    [1] На этом компьютере больше не установлен выбранный браузер ({ $roles }). Ссылки откроются в другом браузере.
   *[other] На этом компьютере больше не установлены выбранные браузеры ({ $roles }). Ссылки откроются в другом браузере.
}
# $browsers lists the installed browsers.
check-browsers-found = Найдены браузеры — { $browsers }.

## The rules. $count is a number, $rules lists names in quotes.

check-rules-off = Нет включённых правил.
# $name is a rule in a list.
check-rule-name = «{ $name }»
# The remaining $count names do not fit.
check-rule-more = { $rules } и ещё { $count }
check-rules-gone = { $count ->
    [1] Назначение правила { $rules } недоступно. Его ссылки открываются в другом месте.
   *[other] Правил с недоступным назначением — { $count } ({ $rules }). Их ссылки открываются в другом месте.
}
check-rules-absent = { $count ->
    [1] У правила { $rules } из другой системы здесь ещё нет назначения. Оно пропускается.
   *[other] Правил из другой системы без местного назначения — { $count } ({ $rules }). Они пропускаются.
}
check-rules-dead = { $count ->
    [1] Ни одна ссылка не подходит под правило { $rules }.
   *[other] Правил, под которые не подойдёт ни одна ссылка, — { $count } ({ $rules }).
}
check-rules-unknown = Не удалось получить список браузеров и проверить, смогут ли правила открыть ссылки.
check-rules-ok = { $count ->
    [1] Правило может сработать. Его назначение доступно.
    [one] Может сработать { $count } правило. Все назначения доступны.
    [few] Могут сработать { $count } правила. Все назначения доступны.
   *[other] Могут сработать { $count } правил. Все назначения доступны.
}

## Which browsers can use the extension

check-extension-unknown = Список браузеров недоступен. Проверить связь расширения с Viareto не удалось.
# $name is a browser and $error is the explanation.
check-extension-failed = Расширение в { $name } не может связаться с Viareto ({ $error }).
check-extension-none = Расширение не может связаться с Viareto ни в одном браузере.
# $browsers lists names.
check-extension-ready = Расширение может связаться с Viareto в { $browsers }.

## Settings of an organization. $why explains the error.

check-unmanaged = На этом компьютере Viareto не управляется организацией.
check-policy-error = Настройки организации не применены из-за ошибки ({ $why }). Сообщите об этом администратору компьютера.
# $organization is the name. $rules and $settings are counts.
check-managed = Под управлением { $organization }. Нельзя изменить { $rules ->
    [one] { $rules } правило
    [few] { $rules } правила
   *[other] { $rules } правил
    } и { $settings ->
    [one] { $settings } настройку
    [few] { $settings } настройки
   *[other] { $settings } настроек
    }.
# $text is the previous sentence. $keys lists unknown settings.
check-policy-unknown = { $text } Эта версия Viareto не распознаёт следующие параметры — { $keys }.

## Settings on several computers. $place is the folder. $why explains the error.

check-folder-local = Настройки хранятся только на этом компьютере.
check-folder-trouble = Viareto не может использовать настройки из папки { $place } ({ $why }) и применяет последнюю доступную копию. Ваши изменения пока остаются на этом компьютере.
check-folder-shared = Настройки для всех ваших компьютеров хранятся в папке { $place }.

## The browser file. $file is its name. $added and $replaced list browser identifiers.

# $why explains the error.
check-file-failed = Файл { $file } не используется из-за ошибки ({ $why }).
check-file-empty = Ваш файл браузеров пуст.
check-file-add = Файл { $file } добавляет { $added }.
check-file-replace = Файл { $file } заменяет встроенные сведения о браузерах { $replaced }.
check-file-both = Файл { $file } добавляет { $added } и заменяет встроенные сведения о браузерах { $replaced }.

## Access to profiles. $browsers lists browser names.

check-profiles-unknown = Не удалось получить список браузеров и узнать, какие у них профили.
check-profiles-refused = Система не разрешает Viareto читать профили в { $browsers }. Ссылки по-прежнему открываются, но выбрать профиль нельзя.
check-profiles-unreadable = Не удалось прочитать список профилей в { $browsers }. Ссылки по-прежнему открываются, но выбрать профиль нельзя.
check-profiles-menus = Система не разрешает Viareto использовать меню { $browsers }. Ссылки по-прежнему открываются, но без выбора профиля или приватного окна.
check-profiles-unseen = Viareto читает список профилей из меню { $browsers }. Откройте браузер хотя бы один раз.
check-profiles-none = Ни в одном браузере нет профилей, доступных Viareto.
check-profiles-ok = Viareto может прочитать список профилей ваших браузеров.

## Slack workspaces

# $count is the number of workspaces.
check-slack-known = { $count ->
    [one] В Slack выполнен вход в { $count } рабочее пространство. Ссылки открываются в приложении.
    [few] В Slack выполнен вход в { $count } рабочих пространства. Ссылки открываются в приложении.
   *[other] В Slack выполнен вход в { $count } рабочих пространств. Ссылки открываются в приложении.
}
check-slack-permission = Система запретила доступ к списку рабочих пространств Slack. Ссылки с доменом рабочего пространства открываются в браузере. Если в ссылке для приложения указан идентификатор пространства, её по-прежнему может открыть Slack.
check-slack-unreadable = Не удалось прочитать список рабочих пространств Slack. Ссылки с доменом рабочего пространства открываются в браузере. Если в ссылке для приложения указан идентификатор пространства, её по-прежнему может открыть Slack.
check-slack-none = В Slack не выполнен вход ни в одно рабочее пространство. Ссылки открываются в браузере.

## Information available when a link arrives. $why is a reason from the system.

check-source-guess = Правила могут учитывать приложение, из которого поступила ссылка. Если система его не указала, Viareto использует активное приложение.
check-source-mostly = Для большинства ссылок рабочая среда скрывает источник. Viareto использует активное приложение. Если ссылку открыла фоновая программа, правило для приложения может сработать неверно.
check-source-no-guesses = Viareto видит, какое приложение запустило его для открытия ссылки. Для некоторых приложений рабочая среда скрывает источник. Тогда правила для приложений не срабатывают.
check-keys-ok = Viareto видит, какие клавиши вы удерживаете при нажатии ссылки. Клавиша альтернативного браузера работает.
check-keys-none = Клавиша альтернативного браузера здесь не работает, так как { $why }.
check-titles-unused = Ни одно правило не проверяет заголовки окон, поэтому Viareto их не читает.
check-titles-ok = Viareto может прочитать заголовок окна, из которого поступила ссылка.
# $name is the permission in the system settings.
check-titles-ask = Одному из правил нужен заголовок окна, но система не разрешает Viareto его читать. Для этого нужно разрешение «{ $name }».
check-titles-refused = Правила не могут учитывать заголовки окон, так как { $why }.
check-titles-unknown = Одному из правил нужен заголовок окна. На странице «Диагностика» в настройках можно узнать, доступен ли он Viareto.
check-picker-pointer = Окно выбора появляется у указателя поверх других окон.
check-picker-window = Рабочая среда размещает окно выбора и передаёт ему ввод с клавиатуры так же, как любому другому окну.
check-picker-none = Окно выбора здесь недоступно, так как { $why }. Ссылки открываются без запроса.
check-own-ok = Viareto получает ссылки из расширения браузера и других программ.
# Leave the viareto: scheme unchanged.
check-own-unknown = Система не распознаёт ссылки, начинающиеся с «viareto:», поэтому запросы из расширения браузера и других программ не доходят до Viareto.
check-clipboard-off = Viareto не читает буфер обмена. Все связанные с ним параметры выключены.
check-clipboard-ok = Viareto читает буфер обмена в соответствии с вашими настройками.
check-clipboard-failed = Скопированные ссылки остаются без изменений, так как { $why }.

## Where to find the browser choice in each installed Microsoft app

check-outlook = В Outlook откройте «Файл» → «Параметры» → «Дополнительно» → «Настройки файлов и браузера».
check-new-outlook = В новом Outlook откройте в параметрах раздел «Общие» → «Файлы и ссылки».
check-teams = В Teams откройте в настройках раздел «Файлы и ссылки».
check-office-none = Outlook и Teams не установлены.
# Follows the list when there is more than one app.
check-office-shared = Выбор в одном приложении действует и в остальных.
# $places contains one or more complete sentences about the apps above.
check-office-apps = У этих приложений есть собственная настройка браузера. Пока вы её не измените, ссылки будут открываться в Microsoft Edge. { $places }

## The test link. $error comes from the system. $app is an app name.

# $why explains why the check cannot run.
check-test-refused = Ссылка не отправлена. { $why }
check-test-failed = Ссылка не отправлена ({ $error }).
check-test-not-opened = Система не открыла ссылку ({ $error }).
# $seconds is how long Viareto waited.
check-test-late = { $seconds ->
    [one] Ссылка отправлена, но не поступила в Viareto за { $seconds } секунду.
    [few] Ссылка отправлена, но не поступила в Viareto за { $seconds } секунды.
   *[other] Ссылка отправлена, но не поступила в Viareto за { $seconds } секунд.
}
check-test-certain = По данным системы, ссылка поступила из { $app }.
check-test-likely = По оценке Viareto, ссылка поступила из { $app }.
check-test-unknown = Система не указала приложение-источник.
# $from is the sentence about the sender.
check-test-arrived = Ссылка поступила в Viareto обычным путём. { $from }
