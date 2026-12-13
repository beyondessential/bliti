// A client fed decoded messages directly, standing in for the real one at the message layer.
//
// This is not a fake Bluetooth stack and does not try to be one: it begins where the protocol half
// leaves off, at the outcomes of MSG, which is exactly the boundary the view is written against.
//
// The device pushes the `default` feed unprompted, so after connect a feed is already running. It is
// declined with pauseFeed (the client closing the stream) and resumed with resumeFeed (a subscribe
// for `default`). Both are recorded in window.__blitiFeeds so the lifecycle can be asserted.
//
// A configuration session (CFG) is a fake device at the same layer. Every message the page sends on it
// is recorded in window.__blitiSent, in order, and window.__blitiAnswers holds the device's scripted
// answers: for each message type, a queue whose next entry is sent back when the page sends one. An
// entry is one outcome or a list of them, where `{ echo: true }` stands for the `configuration` that
// sends back the document the page just proposed (CFG). Anything else a test wants the device to say
// it emits.
//
// A power stream (CTL) is scripted from the same answers, and what the page sends on it is recorded
// in window.__blitiPowerSent, apart from the configuration session's. A curve stream (CRV) is scripted
// the same way, with what the page sends on it in window.__blitiCurveSent: script `curve` for the
// device's first `curves`, and `load` and `reset` for its answers. window.__blitiCurveStream lets a
// test have the device say anything else on it, such as a later `curves`.
//
// A Tailscale stream (TSC) and a Tamanu stream (TMU) are scripted the same way, with what the page
// sends on them in window.__blitiTailscaleSent and window.__blitiTamanuSent, and the latest of each
// reached through window.__blitiTailscaleStream and window.__blitiTamanuStream. A Tailscale act is
// recorded with the members the wasm half would send, leaving out any not given or given empty.
// window.__blitiStanding holds an answer given to every message of its type once that type's queue
// is empty, for a stream the page opens each time a screen shows.
//
// The feed's going-away carries its cause as a test emits it.
//
// window.__blitiReturns scripts reconnecting to a device coming back: one entry per attempt, 'ok' to
// reach it, 'chooser' where it can only be picked again, anything else to fail. An attempt with no
// entry fails. Attempts are counted in window.__blitiReconnects.
//
// Unlocking (CPW) answers `unlocked` for window.__blitiPassword and `cannot-act` at the password for
// anything else, after window.__blitiUnlockDelay milliseconds where set. Each attempt is counted in
// window.__blitiUnlocks, with whether it was the right password; the password itself is kept nowhere.
//
// Setting window.__blitiNothingPicked makes connect fail as a chooser closed with nothing picked does.
// Setting window.__blitiHoldConnect holds connect once a device is picked, until a test calls
// window.__blitiReleaseConnect, and a disconnect meanwhile fails it as letting go of a device does.
//
// A code reads as its own text: whatever follows the last colon, upper-cased behind the prefix, so
// each code a test types is a device of its own. Any text in window.__blitiUnreadable reads as a
// payload version this build does not read.
export const installFakeClient = `
window.__blitiFeeds = []
window.__blitiSent = []
window.__blitiPowerSent = []
window.__blitiCurveSent = []
window.__blitiTailscaleSent = []
window.__blitiTamanuSent = []
window.__blitiAnswers = {}
window.__blitiStanding = {}
window.__blitiSessions = []
window.__blitiPowerStreams = []
window.__blitiCurveStreams = []
window.__blitiTailscaleStreams = []
window.__blitiTamanuStreams = []
window.__blitiReturns = []
window.__blitiReconnects = 0
window.__blitiPassword = 'right'
window.__blitiUnlocks = []
// Short enough that coming back, giving up, reaching a device again and the power-off hold all happen
// within a test.
window.__blitiTimings = { retry: 50, giveUp: 1500, away: 600, grace: 1000, hold: 400 }
window.__blitiClient = {
	unsupported: () => null,
	async readCode(text) {
		const body = text?.split(':').pop().trim()
		if (!body || body === 'nope') throw new Error("This isn't a Tamanu Iti code.")
		const code = 'BLITI:' + body.toUpperCase()
		if ((window.__blitiUnreadable ?? []).includes(code)) {
			throw new Error('That QR code is bliti payload version 9, which this app does not read.')
		}
		const localName = 'AHOW2EZUD4343RQ'
		return { qr: { fake: true }, text: code, suffix: code.slice(-4), svg: '<svg xmlns="http://www.w3.org/2000/svg"/>', version: 1, localName, localNames: [localName] }
	},
	async connect(qr, handlers) {
		if (window.__blitiNothingPicked) {
			const nothing = new Error('No device was picked.')
			nothing.name = 'NothingPicked'
			throw nothing
		}
		handlers.onPicked?.()
		if (window.__blitiHoldConnect) {
			const attempt = (this._attempt = (this._attempt ?? 0) + 1)
			await new Promise((resolve) => (window.__blitiReleaseConnect = resolve))
			if (attempt !== this._attempt) throw new Error('The device was let go of while connecting.')
		}
		this._open(handlers)
	},
	async reconnect(qr, handlers) {
		window.__blitiReconnects++
		const outcome = window.__blitiReturns.shift()
		if (outcome === 'chooser') {
			const chooser = new Error('The device has to be picked again.')
			chooser.name = 'NeedsChooser'
			throw chooser
		}
		if (outcome !== 'ok') throw new Error('Connection attempt failed.')
		this._open(handlers)
	},
	_open({ onEvent, onDisconnected }) {
		this._onEvent = onEvent
		window.__blitiEmit = onEvent
		window.__blitiDisconnect = onDisconnected
		// The device's pushed feed, already running.
		const feed = { source: 'push', open: true, deliver: (event) => feed.open && onEvent(event) }
		window.__blitiFeeds.push(feed)
		this._feed = feed
	},
	pauseFeed() {
		if (this._resuming) this._resuming.cancelled = true
		if (this._feed) {
			this._feed.open = false
			this._feed = null
		}
	},
	async resumeFeed({ onEvent }) {
		if (this._feed || this._resuming) return
		const resuming = { cancelled: false }
		this._resuming = resuming
		if (window.__blitiResumeDelay) {
			await new Promise((r) => setTimeout(r, window.__blitiResumeDelay))
		}
		this._resuming = null
		window.__blitiEmit = onEvent
		const feed = { source: 'subscribe', topic: 'default', open: true, deliver: (event) => feed.open && onEvent(event) }
		window.__blitiFeeds.push(feed)
		if (resuming.cancelled) feed.open = false
		else this._feed = feed
	},
	async configure({ onEvent, onClosed }) {
		if (window.__blitiConfigureFails) throw new Error(window.__blitiConfigureFails)
		const session = { open: true, closedByPage: false }
		window.__blitiSessions.push(session)
		const answer = (message) => {
			const queue = window.__blitiAnswers[message.type]
			const next = Array.isArray(queue) ? queue.shift() : undefined
			if (next === undefined) return
			const said = (event) =>
				event.echo
					? { kind: 'message', message: { type: 'configuration', document: message.document, ...(event.capabilities ? { capabilities: event.capabilities } : {}) } }
					: event
			setTimeout(() => {
				for (const event of Array.isArray(next) ? next : [next]) if (session.open) onEvent(said(event))
			}, 0)
		}
		const send = (message) => {
			if (!session.open) throw new Error('The configuration session has ended.')
			window.__blitiSent.push(message)
			answer(message)
		}
		window.__blitiSession = {
			emit: (event) => session.open && onEvent(event),
			close: (why) => {
				session.open = false
				onClosed?.(why ?? null)
			},
		}
		send({ type: 'configure' })
		return {
			// Copied as the wasm half copies it, by writing it out as JSON.
			propose: (document) => send({ type: 'configuration', document: JSON.parse(JSON.stringify(document)) }),
			scan: (iface) => send(iface ? { type: 'scan', interface: iface } : { type: 'scan' }),
			survey: (iface) => send(iface ? { type: 'survey', interface: iface } : { type: 'survey' }),
			close: () => {
				session.open = false
				session.closedByPage = true
			},
		}
	},
	// A stream the page opens with its first message and both ends then speak on: what the page sends
	// is recorded under the sent name, the stream under the streams name, and a test reaches it under
	// the handle name.
	_exchange({ onEvent, onClosed }, { first, what, sent, streams, handle }) {
		const stream = { open: true, closedByPage: false }
		window[streams].push(stream)
		const send = (message) => {
			if (!stream.open) throw new Error(\`The \${what} has ended.\`)
			window[sent].push(message)
			const queue = window.__blitiAnswers[message.type]
			const next = (Array.isArray(queue) ? queue.shift() : undefined) ?? window.__blitiStanding[message.type]
			if (next === undefined) return
			setTimeout(() => {
				for (const event of Array.isArray(next) ? next : [next]) if (stream.open) onEvent(event)
			}, 0)
		}
		window[handle] = {
			emit: (event) => stream.open && onEvent(event),
			close: (why) => {
				stream.open = false
				onClosed?.(why ?? null)
			},
		}
		send({ type: first })
		return {
			send,
			close: () => {
				stream.open = false
				stream.closedByPage = true
			},
		}
	},
	async power(handlers) {
		const stream = this._exchange(handlers, {
			first: 'power',
			what: 'power stream',
			sent: '__blitiPowerSent',
			streams: '__blitiPowerStreams',
			handle: '__blitiPowerStream',
		})
		return { act: (act) => stream.send({ type: 'act', act }), close: stream.close }
	},
	async curve(handlers) {
		const stream = this._exchange(handlers, {
			first: 'curve',
			what: 'curve stream',
			sent: '__blitiCurveSent',
			streams: '__blitiCurveStreams',
			handle: '__blitiCurveStream',
		})
		return {
			// Copied as the wasm half copies it, by writing it out as JSON.
			load: (document) => stream.send({ type: 'load', document: JSON.parse(JSON.stringify(document)) }),
			reset: () => stream.send({ type: 'reset' }),
			close: stream.close,
		}
	},
	async tailscale(handlers) {
		const stream = this._exchange(handlers, {
			first: 'tailscale',
			what: 'Tailscale stream',
			sent: '__blitiTailscaleSent',
			streams: '__blitiTailscaleStreams',
			handle: '__blitiTailscaleStream',
		})
		return {
			act: (act, members = {}) => {
				const given = Object.fromEntries(Object.entries(members).filter(([, value]) => value))
				stream.send({ type: 'tailscale-act', act, ...given })
			},
			close: stream.close,
		}
	},
	async tamanu(handlers) {
		const stream = this._exchange(handlers, {
			first: 'tamanu',
			what: 'Tamanu stream',
			sent: '__blitiTamanuSent',
			streams: '__blitiTamanuStreams',
			handle: '__blitiTamanuStream',
		})
		return { act: (act) => stream.send({ type: 'tamanu-act', act }), close: stream.close }
	},
	async unlock(password) {
		const right = password === window.__blitiPassword
		window.__blitiUnlocks.push(right)
		if (window.__blitiUnlockDelay) await new Promise((r) => setTimeout(r, window.__blitiUnlockDelay))
		return right
			? { kind: 'message', message: { type: 'unlocked' } }
			: { kind: 'message', message: { type: 'cannot-act', act: 'unlock', at: "$['password']", reason: 'Wrong password.' } }
	},
	disconnect() {
		this._feed = null
		this._attempt = (this._attempt ?? 0) + 1
	},
}
`

/// Take the application to an open channel, with the code read, the device found, and its feed's
/// first batch ended with `facts` in it. The Status screen is titled with the code's last four
/// characters, unless one of `facts` is its hostname (STAT).
export async function openChannel(page, ...facts) {
	await openChecking(page)
	await feed(page, ...facts)
}

/// Take the application to an open channel whose feed has not yet ended its first batch.
export async function openChecking(page) {
	await page.addInitScript(installFakeClient)
	await page.goto('/')
	await typeCode(page, 'BLITI:AHFYTP4T6K2M9WQX')
	await page.getByRole('button', { name: 'Find my Iti' }).click()
	await page.getByRole('button', { name: 'Disconnect' }).waitFor()
}

/// The title of the Status screen of the device `openChannel` reaches, where it reports no hostname.
export const UNNAMED = '9WQX'

/// Enter a code's text under Advanced, opening it first where it is closed (WEB).
export async function typeCode(page, text) {
	const field = page.getByPlaceholder('BLITI:...')
	if (!(await field.isVisible())) await page.getByText('Advanced', { exact: true }).click()
	await field.fill(text)
	await page.getByRole('button', { name: 'Use', exact: true }).click()
}

/// Turn dev mode on, or off again, by tapping the screen's title seven times in a row (WEB).
export async function devMode(page) {
	await page.locator('.heading.title h1').click({ clickCount: 7 })
}

/// Feed one message or outcome, as the protocol half would have described it.
export async function emit(page, event) {
	await page.evaluate((event) => window.__blitiEmit(event), event)
}

/// Feed one batch of facts and readings: each event, then `end-of-batch` (NFO).
export async function feed(page, ...events) {
	await page.evaluate(
		(events) => {
			for (const event of events) window.__blitiEmit(event)
			window.__blitiEmit({ kind: 'message', message: { type: 'end-of-batch' } })
		},
		events,
	)
}

/// Close the channel the way the connection ending does, optionally with a reason.
export async function closeChannel(page, why) {
	await page.evaluate((why) => window.__blitiDisconnect(why ?? undefined), why ?? null)
}

/// A device's message, as the protocol half describes one it understood.
export const message = (body) => ({ kind: 'message', message: body })

/// Script the device's next answers to messages of `type`, one entry per message the page sends.
export async function answer(page, type, ...entries) {
	await page.evaluate(
		([type, entries]) => {
			window.__blitiAnswers[type] = [...(window.__blitiAnswers[type] ?? []), ...entries]
		},
		[type, entries],
	)
}

/// Every message the page has sent on configuration sessions, in order.
export async function sent(page) {
	return page.evaluate(() => window.__blitiSent)
}

/// Have the device say something on the open configuration session.
///
/// The screen renders that it is asking the device before the session exists: it opens one only once
/// the wasm module has loaded, so a test that asserts on the waiting state reaches here while the
/// handle is still absent. Waiting for it is what the screen's own spinner is waiting for.
export async function say(page, event) {
	await page.waitForFunction(() => window.__blitiSession !== undefined)
	await page.evaluate((event) => window.__blitiSession.emit(event), event)
}

/// A `state` as the device sends it: not busy, its configuration applied, and the state of each
/// candidate, unless a test says otherwise.
export const stateOf = ({ busy = false, outcome = 'applied', failure, attachments = [], capabilities } = {}) =>
	message({
		type: 'state',
		busy,
		outcome,
		...(failure ? { failure } : {}),
		attachments,
		...(capabilities ? { capabilities } : {}),
	})

/// The `configuration` that sends back the document the page proposed, saying the device saved it,
/// with `capabilities` where they changed (CFG).
export const echo = (capabilities) => ({ echo: true, capabilities })

/// What a device sends on saving a proposal that then fails at `at`: the document back, then the
/// outcome. `reached` is the verification stage where a candidate's verification stopped.
export const failsAt = (at, reason, reached) => [
	echo(),
	stateOf({ outcome: 'verifying' }),
	stateOf({ outcome: 'failed', failure: { at, reason, ...(reached ? { reached } : {}) } }),
]

/// What a device sends on refusing a proposal: the refusal, then the configuration it holds,
/// unchanged, then the state that follows it (CFG).
export const refusing = (at, reason, held, outcome = 'applied') => [
	message({ type: 'cannot-configure', at, reason }),
	message({ type: 'configuration', document: held }),
	stateOf({ outcome }),
]

/// Take the application to the network screen of a device answering `configure` with `document` and
/// `capabilities`, then its `state`: `states` for each candidate, and `busy`, `outcome` and `failure`
/// where a test wants the device in another state.
export async function openNetwork(page, { document, capabilities, states, busy, outcome, failure }) {
	await openChannel(page)
	await answer(page, 'configure', [
		message({ type: 'configuration', document, capabilities }),
		stateOf({ busy, outcome, failure, attachments: states }),
	])
	await openNetworkScreen(page)
	await page.getByRole('heading', { name: 'Connections' }).waitFor()
}

/// Open Advanced on the Status screen, where it is closed (STAT).
export async function openAdvanced(page) {
	const advanced = page.getByRole('button', { name: 'Advanced' })
	if ((await advanced.getAttribute('aria-expanded')) !== 'true') await advanced.click()
}

/// Go from the Status screen to the network settings screen, under Advanced (STAT).
export async function openNetworkScreen(page) {
	await openAdvanced(page)
	await page.getByRole('button', { name: 'Network settings' }).click()
}

/// Go from the Status screen to all the readings, under Advanced (STAT).
export async function openReadings(page) {
	await openAdvanced(page)
	await page.getByRole('button', { name: 'All readings' }).click()
}

/// Go from the Status screen to the power and battery screen, under Advanced (STAT).
export async function openPower(page) {
	await openAdvanced(page)
	await page.getByRole('button', { name: 'Power and battery' }).click()
}

/// Each attempt to unlock, as whether it carried the right password.
export async function unlocks(page) {
	return page.evaluate(() => window.__blitiUnlocks)
}

/// The `control-protection` fact (NFO): `password`, `open`, or null for broken.
export const protection = (value) =>
	message({
		type: 'fact',
		at: 1,
		fact: 'control-protection',
		kind: 'text',
		...(value === null ? { traits: { status: { is: 'broken', reason: 'cannot tell' } } } : { value, traits: { status: { is: 'passed' } } }),
	})

/// Every message the page has sent on power streams, in order.
export async function powerSent(page) {
	return page.evaluate(() => window.__blitiPowerSent)
}

/// Every message the page has sent on curve streams, in order.
export async function curveSent(page) {
	return page.evaluate(() => window.__blitiCurveSent)
}

/// Have the device say something on the open curve stream.
export async function sayOnCurve(page, event) {
	await page.waitForFunction(() => window.__blitiCurveStream !== undefined)
	await page.evaluate((event) => window.__blitiCurveStream.emit(event), event)
}

/// Script the outcome of each attempt to reach a device coming back: 'ok', 'chooser', or a failure.
export async function returns(page, ...outcomes) {
	await page.evaluate((outcomes) => window.__blitiReturns.push(...outcomes), outcomes)
}

/// Have the device answer every `tailscale` and every `tamanu` the page opens with `tailscale` and
/// `tamanu` as its acts, where each is given, so each screen that opens a stream is answered alike.
export async function standingActs(page, { tailscale, tamanu }) {
	await page.evaluate(
		([tailscale, tamanu]) => {
			if (tailscale) window.__blitiStanding.tailscale = { kind: 'message', message: { type: 'tailscale-acts', acts: tailscale } }
			if (tamanu) window.__blitiStanding.tamanu = { kind: 'message', message: { type: 'tamanu-acts', acts: tamanu } }
		},
		[tailscale, tamanu],
	)
}

/// Every message the page has sent on Tailscale streams, in order.
export async function tailscaleSent(page) {
	return page.evaluate(() => window.__blitiTailscaleSent)
}

/// Every message the page has sent on Tamanu streams, in order.
export async function tamanuSent(page) {
	return page.evaluate(() => window.__blitiTamanuSent)
}

/// Have the device say something on the latest Tailscale stream.
export async function sayOnTailscale(page, body) {
	await page.waitForFunction(() => window.__blitiTailscaleStream !== undefined)
	await page.evaluate((event) => window.__blitiTailscaleStream.emit(event), message(body))
}

/// Have the device say something on the latest Tamanu stream.
export async function sayOnTamanu(page, body) {
	await page.waitForFunction(() => window.__blitiTamanuStream !== undefined)
	await page.evaluate((event) => window.__blitiTamanuStream.emit(event), message(body))
}

/// The open and closed Tailscale and Tamanu streams, as `{ open, closedByPage }` each.
export async function actStreams(page) {
	return page.evaluate(() => ({ tailscale: window.__blitiTailscaleStreams, tamanu: window.__blitiTamanuStreams }))
}

/// Open `path` with the real client in place, as an operator reaches the fake device of WEB and PWEB,
/// with the waits of the harness. Chromium has no Web Bluetooth, which is a browser that cannot open
/// a channel at all; `bluetooth` gives it a stand-in that is never called, since the fake never
/// touches it.
export async function openReal(page, path, { bluetooth = true } = {}) {
	// Over any a test set before it.
	await page.addInitScript(() => (window.__blitiTimings = { retry: 50, giveUp: 1500, away: 600, grace: 1000, hold: 400, ...window.__blitiTimings }))
	if (bluetooth) await page.addInitScript(() => Object.defineProperty(navigator, 'bluetooth', { value: {}, configurable: true }))
	await page.goto(path)
}

/// The button that reaches the fake device, which dev mode offers (WEB, PWEB).
export const fakeButton = (page) => page.getByRole('button', { name: 'Use the fake Iti' })
