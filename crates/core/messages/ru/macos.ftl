### Messages from macOS

## The system settings. Match the names of pages in this version of macOS.

# Through macOS 26.
mac-accessibility = Универсальный доступ
# macOS 27 through 27.2.
mac-device-control = Управление устройством и доступ к данным
# From macOS 27.3 on.
mac-protection = Обход защиты системы и приложений

## Reading the preferences of an organization

mac-large-value = слишком большое число
mac-no-dictionary = ожидался словарь
mac-not-value = значение должно быть строкой, числом, списком или логическим значением

## An app for a website

mac-no-app-profile = приложение не найдено ни в одном профиле браузера
mac-no-app-browser = браузер этого приложения не установлен

## Profiles, windows and the source of a click

mac-no-menu = изолированное приложение не может использовать меню другого приложения
mac-no-source = ссылка поступила не от системы
mac-menu-denied = macOS не разрешает Viareto использовать это меню
mac-launch-failed = приложение не запустилось
mac-no-app = программу запустили вне приложения
system-unknown-source = неизвестно, из какого приложения поступила ссылка
mac-sandbox-access = эта версия не может запросить доступ к данным других приложений
mac-sandbox-titles = в этой версии из-за изоляции приложения недоступны заголовки окон
mac-sandbox-arguments = изоляция приложения не позволяет Viareto передавать браузеру параметры запуска
mac-no-title-access = macOS пока не разрешает Viareto читать заголовок
system-no-processes = не удалось прочитать список процессов
mac-no-title = у приложения нет окна с заголовком или macOS не разрешает Viareto его прочитать

## Launching applications and shortcuts

# open is the name of the command. $status comes from the system.
mac-open-ended = команда open завершилась со статусом { $status }
mac-no-shortcuts = изоляция приложения не позволяет Viareto выполнять быстрые команды
# $name is an app name.
system-not-installed = приложение { $name } не установлено
# $path names a file or folder.
system-not-found = путь { $path } не существует

## Access to the settings folder across launches in the App Sandbox
mac-folder-remember = Viareto не удалось сохранить разрешение на доступ к этой папке. Выберите папку ещё раз.
mac-folder-denied = У Viareto нет доступа к этой папке. Проверьте, доступна ли она. Если нужно, отключите общие настройки и выберите папку заново.

# The user has chosen another folder than the one of the browser.
mac-other-folder = Профили находятся в другой папке: { $folder }. Откройте панель ещё раз и выберите её.

# The user has chosen another folder than the one for scripts.
mac-script-folder = Скрипты для Viareto хранятся в другой папке: { $folder }. Откройте панель ещё раз и подтвердите её.
# $error comes from the system.
mac-script-failed = скрипт для браузеров завершился с ошибкой: { $error }

## Default browser

mac-default-ask = macOS принимает запрос только от самого приложения. Используйте его меню
mac-default-remove = в macOS вернуть ссылки браузеру может только само приложение. Откройте раздел «Дополнительно» в настройках Viareto или выберите другой браузер по умолчанию в разделе «Рабочий стол и Dock» системных настроек

## What macOS can tell Viareto

mac-no-keys = macOS не сообщает, какие клавиши нажаты
mac-no-session = процесс работает вне графического сеанса
mac-no-focus = в macOS для этого есть фильтр фокусирования

## Starting another instance of an application. $path names its bundle.

mac-missing-bundle = не удалось найти { $path }
# $status is the error code from macOS.
mac-no-start = не удалось запустить { $path } (ошибка { $status })

## Reading the clipboard

# $code is the signed error code.
mac-clipboard-error = буфер обмена вернул ошибку { $code }
mac-clipboard-none = буфер обмена недоступен
mac-clipboard-many = слишком много объектов
mac-clipboard-no-forms = у объекта нет представлений
mac-clipboard-no-content = в этом представлении нет данных

## Start at login

mac-no-startup = система не поддерживает запуск приложений при входе
mac-startup-old = для запуска при входе нужна macOS 13 или новее
mac-startup-app = при входе можно запускать только само приложение
