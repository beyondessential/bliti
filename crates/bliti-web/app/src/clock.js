// The device's clock, as the feed shows it, and the countdown of the window a press of the USER
// button opens (NFO, BTC). The device stamps what it reports in milliseconds since it booted, so its
// time now is read off the newest stamp the feed carried, counted on from when that arrived.

import { useEffect, useState } from 'react'

/// The device's clock as `batch` shows it: the newest stamp in it, and when the batch arrived. Null
/// where the batch carries no stamp.
export function clockOf(batch, local = Date.now()) {
	const stamps = batch.map((entry) => entry.at).filter((at) => typeof at === 'number')
	return stamps.length > 0 ? { at: Math.max(...stamps), local } : null
}

/// How many seconds the window `entry` reports has left by `clock`, or null where it cannot be told.
export function windowLeft(entry, clock, now = Date.now()) {
	if (!entry || typeof entry.value !== 'number' || !clock) return null
	const deviceNow = clock.at + (now - clock.local)
	return Math.max(0, entry.value - (deviceNow - entry.at) / 1000)
}

/// A countdown as minutes and seconds, `9:05`.
export function formatCountdown(seconds) {
	const whole = Math.ceil(seconds)
	return `${Math.floor(whole / 60)}:${String(whole % 60).padStart(2, '0')}`
}

/// The time now, moved on every second while `ticking`, so a countdown redraws.
export function useNow(ticking) {
	const [now, setNow] = useState(() => Date.now())
	useEffect(() => {
		if (!ticking) return
		setNow(Date.now())
		const timer = setInterval(() => setNow(Date.now()), 1000)
		return () => clearInterval(timer)
	}, [ticking])
	return now
}
