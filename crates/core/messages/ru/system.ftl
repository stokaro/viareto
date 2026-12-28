### Messages from the operating system

## A file, program or registry key and the original error

# Leave the system message in $error intact.
system-detail = { $name }: { $error }
# Why a platform cannot assign a shortcut through a desktop portal.
system-keys-here = здесь программа сама обрабатывает нажатия клавиш

## Running a program for a rule. $folder is a path. $error comes from the system.

program-path = не удалось прочитать путь { $folder }
program-write = не удалось записать файл в { $folder } ({ $error })
# $code is the exit code.
program-code = программа завершилась с кодом { $code }
# $status describes how the program ended.
program-status = программа завершилась раньше времени ({ $status })
# $seconds is the time limit.
program-time = { $seconds ->
    [one] программа не завершилась за { $seconds } секунду
    [few] программа не завершилась за { $seconds } секунды
   *[other] программа не завершилась за { $seconds } секунд
}

## What needs the running application

system-no-copy = скопированные данные сразу исчезнут, так как Viareto не запущено
system-no-front = только запущенное приложение Viareto видит, какой браузер был активен

## Handing a link to the running application

handover-command = ссылку отправила команда
handover-version = версии программ различаются
handover-silent = программа не отвечает
handover-no-window = программа работает без окон
handover-no-answer = запущенное приложение не ответило
handover-message = сообщение из другой версии
handover-cannot = здесь это действие недоступно
handover-next = нажатие для следующего экземпляра
handover-stuck = отправитель не завершил передачу
handover-stopped = ссылки больше не поступают ({ $error })
# $name is an environment variable.
system-missing-variable = переменная окружения { $name } не задана

## The browser extension, profiles and web apps

system-no-extension = расширение Viareto в этом браузере не ответило
# $name is Flatpak or Snap.
host-sandbox = приложение из { $name } не может запускать программы за пределами этой среды
system-unsupported = эта система не поддерживается
host-no-folder = Viareto не знает, где приложение хранит данные
host-missing = путь { $path } отсутствует или указан неверно
# $key is a Windows registry key.
host-registry = в реестре нет ключа { $key }
# $site is a web origin.
web-app-site = приложение открывает только страницы сайта { $site }
web-app-web = приложение открывает только веб-страницы

## Using a menu of Safari

safari-read = не удалось прочитать меню браузера
safari-missing = в меню браузера нет этого профиля
safari-no-private = в меню браузера нет команды для приватного окна
safari-no-window = браузер не открыл окно
safari-no-answer = меню браузера не отвечает
safari-wrong-profile = браузер открыл окно другого профиля
safari-not-private = браузер открыл обычное окно вместо приватного
safari-not-front = окно браузера не стало активным

## Files, folders and preferences. $path and $folder are paths.

system-not-file = это не файл
system-no-parent = у пути { $path } нет родительской папки
system-copies = слишком много старых копий { $path }
# $name identifies the app.
system-preferences = настройки { $name }
system-no-folder = папка { $folder } не существует
