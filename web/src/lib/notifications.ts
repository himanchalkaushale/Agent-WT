const STORAGE_KEY = 'agentwt-notifications'

function supported() {
  return typeof window !== 'undefined' && 'Notification' in window
}

export async function requestNotificationPermission() {
  if (!supported()) return false
  if (Notification.permission === 'granted') return true
  if (Notification.permission === 'denied') return false
  const result = await Notification.requestPermission()
  return result === 'granted'
}

export function notificationsEnabled() {
  return (
    supported() &&
    Notification.permission === 'granted' &&
    window.localStorage.getItem(STORAGE_KEY) !== 'off'
  )
}

export function setNotificationsEnabled(enabled: boolean) {
  window.localStorage.setItem(STORAGE_KEY, enabled ? 'on' : 'off')
}

export function notifyDesktop(title: string, body: string) {
  if (!notificationsEnabled()) return
  try {
    new Notification(title, { body, tag: 'agentwt', silent: false })
  } catch {
    // Notification failures are never fatal for the UI.
  }
}