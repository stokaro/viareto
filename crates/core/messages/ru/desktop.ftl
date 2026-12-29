### Starting and stopping the desktop application

## Messages from the program, including a start without a window.
## $why is an explanation. $error comes from the system.

start-another = Viareto уже запущено
start-beside = Viareto уже запущено, этот экземпляр завершает работу
start-silent = запущенное приложение Viareto не отвечает
start-no-window = запущенное приложение Viareto не может показать окно. Причина — { $why }
start-display = Viareto не может подключиться к дисплею. Ошибка — { $error }
start-linux-shell = Установите версию Viareto для GTK или Plasma. Не удалось запустить приложение ({ $error }).
start-no-display = здесь Viareto не может открыть окно
start-stays = запущенное приложение Viareto не завершает работу
start-unsupported = эта система не поддерживается
start-missed = запущенное приложение Viareto не приняло ссылку. Причина — { $why }
start-share-read = Не удалось прочитать ссылку из меню «Поделиться».
start-share-links = Отправьте полную ссылку с http:// или https://. Если ссылок несколько, поместите каждую на отдельной строке.
start-not-listening = ссылки из других программ больше не поступают. Причина — { $why }
start-role = Viareto позже обнаружит смену браузера по умолчанию. Причина — { $why }
start-clipboard = скопированные ссылки останутся без изменений. Причина — { $why }
start-copy = скопированная ссылка осталась без изменений. Причина — { $why }
start-history = не удалось записать историю. Ошибка — { $error }
start-settings = не удалось прочитать настройки. Ошибка — { $error }
# $file is a path. Keep the command unchanged.
start-rules = нет окна для просмотра правил из файла { $file }. Добавьте их командой viareto-cli rules import
# $argument is what the user typed. Keep the command unchanged.
start-argument = { $argument } не является ссылкой. См. viareto --help

## What the desktop program prints for --help. Leave the commands unchanged.

start-help = Использование: viareto [ССЫЛКА...]

    Opens each link where the rules say. Without a link it starts the application, or shows the settings of the one that runs.

    The settings and the rules on the command line:
      viareto-cli features    what is planned and built on each platform
      viareto-cli --help      every command

## Commands from the Shortcuts app on macOS

# $command is the name of a command.
action-unknown = { $command } нельзя использовать как команду для действия
# $program is the name of an executable. $error comes from the system.
action-failed = не удалось запустить { $program }. Ошибка — { $error }

## Replies to the browser. The protocol stays in English.

page-local = viareto-cli самостоятельно отвечает на этот запрос
page-no-link = это не ссылка на страницу
page-no-browser = неизвестно, какой браузер отправил запрос
page-ending = Viareto завершает работу

## Explanations from the desktop. $error comes from the system.

shell-handoff = Страница с другого устройства не поступила. Ошибка — { $error }
shell-bus = Не удалось передать ссылки по D-Bus. Ошибка — { $error }
shell-default-bundle = В macOS браузером по умолчанию может стать только приложение в пакете .app. Viareto запущено без него.
shell-notices-bundle = В macOS уведомления могут отправлять только приложения в пакетах .app. Viareto запущено без него.
shell-notices-mac = macOS не показывает уведомления Viareto. Разрешите их в разделе «Уведомления» системных настроек.
shell-notices-windows = Windows не показывает уведомления Viareto. Разрешите их в разделе «Параметры» → «Система» → «Уведомления».
shell-all-notices-windows = В Windows отключены уведомления всех приложений. Разрешите их в разделе «Параметры» → «Система» → «Уведомления».
shell-notices-policy = Администратор компьютера отключил уведомления.
shell-no-notices-windows = Windows не показывает уведомления Viareto.
shell-no-notices-linux = Эта среда рабочего стола не показывает уведомления.

## Why the application that sent a link is unknown

sender-other-device = страница поступила с другого устройства
sender-airdrop = ссылка поступила по AirDrop
sender-program = ссылку отправила программа без идентификатора приложения
sender-unnamed = система не указала отправителя
