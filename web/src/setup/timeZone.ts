// The time zone first setup is prefilled with, and the ones it suggests (S-001,
// ADR-0030). Which names are valid is the backend's to say (ADR-0049).

/** The browser's IANA time zone, or '' if it does not know it. */
export function browserTimeZone(
  resolve: () => string | undefined = () => Intl.DateTimeFormat().resolvedOptions().timeZone,
): string {
  try {
    const zone = resolve()
    return zone && zone !== 'Etc/Unknown' ? zone : ''
  } catch {
    return ''
  }
}

/** The time zones the browser knows, as suggestions while typing. */
export function timeZoneSuggestions(): string[] {
  try {
    return Intl.supportedValuesOf('timeZone')
  } catch {
    return []
  }
}
