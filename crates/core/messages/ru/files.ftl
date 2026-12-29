### Reading and saving settings

## Problems in the settings file. $name is a section and $error is the original error.

# $other includes the quotes. Keep "app" and "off" as written.
settings-app-value = вместо { $other } укажите «app», «off» или назначение
settings-object = файл не содержит объект JSON
settings-invalid = неверный формат JSON в файле ({ $error })
settings-version-value = значение { $number } не подходит для версии файла
# Keep schema_version as written.
settings-version-missing = в файле нет поля schema_version
# Keep apps as written. $service is the name used in the file.
settings-app-error = apps, { $service } — { $error }
settings-section = { $name } — { $error }
# $number is the position in the list, starting at one.
settings-entry = { $name }, запись { $number } — { $error }
settings-new-version = файл настроек версии { $version } создан в более новой версии Viareto. Здесь он доступен только для чтения
settings-save-failed = не удалось сохранить настройки ({ $error })

## Recovery. $error can be a system message. $place is the name of a backup file.

settings-keep-last = Не удалось прочитать настройки ({ $error }). Используются последние доступные.
# $why is the reason.
settings-forgot-folder = { $why }. Копия сохранена как { $place }. Снова выберите папку с настройками.
# $problems lists the parts that could not be read.
settings-partial-shared = На этом компьютере не удалось прочитать часть настроек из папки ({ $problems }). Для них используются значения по умолчанию. Файл остался без изменений.
# The last sentence appears only if saving the repaired file failed.
settings-repaired = Не удалось прочитать часть настроек ({ $problems }). Для них используются значения по умолчанию. Прежний файл сохранён как { $place }.{ $failed ->
    [true] {" "}Не удалось записать исправленный файл ({ $error }).
   *[false] { "" }
}
settings-backup-failed = Не удалось прочитать часть настроек ({ $problems }). Для них используются значения по умолчанию. Не удалось сохранить резервную копию файла ({ $error }).
settings-managed-unreadable = Настройки организации не применены, так как их не удалось прочитать ({ $why }).

## Times and keyboard shortcuts in the settings file

# $text includes the quotes. Keep the 24-hour time format.
settings-not-time = вместо { $text } укажите время в формате 09:00
# $name includes the quotes.
settings-not-key = клавиши с названием { $name } нет

## Settings of an organization. Keep policy names and keys as written.
## $name is a policy, $section is part of it and $error is the original error.

policy-not-object = { $name } должно быть объектом
policy-section = { $name }, { $section }
policy-section-object = { $name }, { $section } должно быть объектом
policy-problems = { $name }, { $problems }
# $rules is the key for the list of rules.
policy-not-list = { $rules } должно быть списком
# $number is a rule number, starting at one.
policy-rule-error = { $rules }, правило { $number } — { $error }
policy-rule-modes = { $rules }, правило { $number } — режимы задаёт пользователь
# $name is a rule name.
policy-rule-unknown = { $rules }, правило { $number } «{ $name }»
policy-invalid = в { $name } неверный формат JSON ({ $error })
# Keep true and false as written.
policy-boolean = { $name } должно иметь значение true или false
policy-json = неверный формат JSON ({ $error })
policy-text = { $name } должно быть строкой
# The subject of the sentence below.
policy-rule = Правило «{ $name }»
# $what names a rule or setting and $by is an organization.
policy-refused = { $what } под управлением { $by }. Изменить здесь нельзя

## Settings in a shared folder. $name is the name of a file and $why is the problem with it.

shared-invalid = неверные данные ({ $error })
shared-other-system = это для другой системы
shared-read = не удалось прочитать { $name } ({ $why })
# $file_name is the name of the file. $version is the format version.
shared-newer = файл { $file_name } версии { $version } создан в более новой версии Viareto
shared-already = настройки уже хранятся в папке
shared-changed = Файл настроек в этой папке изменился. Выберите папку ещё раз
shared-not-object = нет объекта JSON
shared-json = неверный формат JSON ({ $error })
# Keep schema_version as written.
shared-no-version = нет поля schema_version
# $name is a rule name.
shared-rule-conflict = Правило «{ $name }» изменили на двух компьютерах. Действует более позднее изменение. Другой вариант сохранён ниже как отключённое правило.
# $name is a mode name.
shared-mode-conflict = Режим «{ $name }» изменили на двух компьютерах. Действует более позднее изменение.
# Name written into the shared file. All computers use the same English name.
shared-rule-copy = { $name } (другой компьютер)
