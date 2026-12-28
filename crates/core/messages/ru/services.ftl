### Services, browsers and modes

## Why a service cannot open its link in its own app

service-cannot-open = приложение не может открыть такую ссылку
service-no-workspace = в приложении не выполнен вход в рабочее пространство, на которое ведёт ссылка
service-other-workspace = ссылка ведёт в другое рабочее пространство
service-access = система не разрешает Viareto узнать, в какие рабочие пространства выполнен вход
service-unreadable = не удалось прочитать список рабочих пространств

## Browser definitions and Firefox profiles

# $found is the file version. $version is the supported version.
browser-file-version = версия файла — { $found }, а эта версия Viareto читает файлы версии { $version }
# Fallback when Firefox supplies no name for a container. $number is its identifier.
browser-container = Контейнер { $number }
# The names of a Firefox profile and a container inside it.
browser-container-profile = { $profile }, { $container }
# The built-in mode, shown beside the modes that the user has named.
mode-default = По умолчанию

## The console of a user script. The script’s own messages stay as they are.

console-truncated = Остальные строки пропущены.
console-unknown = ошибка без описания
# $text comes from the script. $line is the line number in its source.
console-line = { $text } (строка { $line })
