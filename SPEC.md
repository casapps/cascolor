# Project implementation choices

## Localization and date/time

- Date and time formatting uses the `time` crate and its format-description syntax.
- Locale catalogs are UTF-8 JSON files in `src/common/i18n/locales/`.
- The locale is selected from the first supported language in `LC_ALL`,
  `LC_MESSAGES`, and `LANG`, in that order; English is the fallback.
- Dates use the system local time zone. Machine-readable timestamps remain
  Unix seconds or RFC 3339 UTC values, according to the output contract.
- Locale month names and Arabic-Indic digits are supplied by the locale catalog.

## App reset

app_reset: true
reset_cutoff: 202612311725
set_by: specification
