### Reading and saving settings

## Problems in the settings file. $name is a section and $error is the original error.

# $other includes the quotes. Keep "app" and "off" as written.
settings-app-value = { $other } is neither "app", "off" nor a destination
settings-object = the file does not hold a JSON object
settings-invalid = the file is not valid JSON: { $error }
settings-version-value = { $number } is not a version of the file
# Keep schema_version as written.
settings-version-missing = the file has no schema_version
# Keep apps as written. $service is the name used in the file.
settings-app-error = apps, { $service }: { $error }
settings-section = { $name }: { $error }
# $number is the position in the list, starting at one.
settings-entry = { $name }, entry { $number }: { $error }
settings-new-version = the settings file has version { $version } and belongs to a newer Viareto; this one reads it and does not change it
settings-save-failed = the settings cannot be saved: { $error }

## Recovery. $error can be a system message. $place is the name of a backup file.

settings-keep-last = The settings cannot be read, so the last known ones are used: { $error }
# $why is the reason.
settings-forgot-folder = { $why }. It is kept as { $place }. Choose the folder with your settings again.
# $problems lists the parts that could not be read.
settings-partial-shared = A part of the settings in the folder cannot be read here and uses its defaults: { $problems }. The file stays as it is.
# The last sentence appears only if saving the repaired file failed.
settings-repaired = A part of the settings could not be read and uses its defaults: { $problems }. The old file is kept as { $place }.{ $failed ->
    [true] {" "}The repaired file cannot be written: { $error }.
   *[false] { "" }
}
settings-backup-failed = A part of the settings could not be read and uses its defaults: { $problems }. The file cannot be set aside: { $error }.
settings-managed-unreadable = What your organization has set cannot be read, so it does not count: { $why }.

## Times and keyboard shortcuts in the settings file

# $text includes the quotes. Keep the 24-hour time format.
settings-not-time = { $text } is no time such as 09:00
# $name includes the quotes.
settings-not-key = there is no key with the name { $name }

## Settings of an organization. Keep policy names and keys as written.
## $name is a policy, $section is part of it and $error is the original error.

policy-not-object = { $name } is no object
policy-section = { $name }, { $section }
policy-section-object = { $name }, { $section } is no object
policy-problems = { $name }, { $problems }
# $rules is the key for the list of rules.
policy-not-list = { $rules } is no list
# $number is a rule number, starting at one.
policy-rule-error = { $rules }, rule { $number }: { $error }
policy-rule-modes = { $rules }, rule { $number }: the modes belong to the user
# $name is a rule name.
policy-rule-unknown = { $rules }, rule { $number } “{ $name }”
policy-invalid = { $name } is not valid JSON: { $error }
# Keep true and false as written.
policy-boolean = { $name } is neither true nor false
policy-json = not valid JSON: { $error }
policy-text = { $name } is no text
# The subject of the sentence below.
policy-rule = The rule “{ $name }”
# $what names a rule or setting and $by is an organization.
policy-refused = { $what } is managed by { $by } and cannot be changed here

## Settings in a shared folder. $name is the name of a file and $why is the problem with it.

shared-invalid = it is not valid: { $error }
shared-other-system = it is for another system
shared-read = { $name } cannot be read: { $why }
# $file_name is the name of the file. $version is the format version.
shared-newer = { $file_name } has version { $version } and belongs to a newer Viareto
shared-already = the settings are in a folder already
shared-changed = The settings file in this folder changed. Choose the folder again
shared-not-object = it does not hold a JSON object
shared-json = it is not valid JSON: { $error }
# Keep schema_version as written.
shared-no-version = it has no schema_version
# $name is a rule name.
shared-rule-conflict = The rule “{ $name }” was changed on two computers. The later change counts, and the other one is the rule below it, which is switched off.
# $name is a mode name.
shared-mode-conflict = The mode “{ $name }” was changed on two computers, and the later change counts.
# Name written into the shared file. All computers use the same English name.
shared-rule-copy = { $name } (other computer)
