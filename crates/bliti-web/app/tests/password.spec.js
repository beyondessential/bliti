// The device password of WEB: asked where the operator does something the channel must be unlocked
// for under CPW, only then, and never again on a channel once it is unlocked. Driven through a fake
// device at the message layer, which unlocks for window.__blitiPassword alone.

import { expect, test } from '@playwright/test'

import { IN_FORCE, PI, open as openCandidate } from './network-fixtures.js'
import {
	answer,
	closeChannel,
	curveSent,
	devMode,
	emit,
	fakeButton,
	feed,
	message,
	openChannel,
	openNetworkScreen,
	openPower,
	openReadings,
	openReal,
	powerSent,
	protection,
	returns,
	say,
	sayOnCurve,
	sayOnTailscale,
	sayOnTamanu,
	sent,
	standingActs,
	stateOf,
	tailscaleSent,
	tamanuSent,
	unlocks,
} from './fake-client.js'
import { ON_CABLE, SHARING, STAFF, address, carrier, openSetup, openWay, proposals, title } from './setup-fixtures.js'

const fact = (name, value) => message({ type: 'fact', at: 1, fact: name, kind: 'text', value, traits: { status: { is: 'passed' } } })
const charge = message({
	type: 'reading',
	at: 1,
	measurement: 'battery-charge',
	kind: 'fraction',
	value: 0.8,
	traits: { status: { is: 'passed' }, battery: { name: 'built-in' } },
})
const CURVES = {
	type: 'curves',
	document: { discharging: { points: [[3, 0], [4.2, 1]], 'learnt-from': 1, error: 0.1, duration: 3600 } },
}
const LOCKED = message({ type: 'locked' })

/// `document` with every wireless passphrase withheld, as a device sends it to a channel not unlocked.
const withholding = (document) => ({
	...document,
	attachments: document.attachments.map((each) => (each.security ? { ...each, security: { ...each.security, passphrase: null } } : each)),
})

const field = (page) => page.getByRole('textbox', { name: 'Device password' })
const dialog = (page, name) => page.getByRole('alertdialog', { name })
const acts = async (page) => (await powerSent(page)).filter((each) => each.type === 'act')
const row = (page, name) => page.locator('.health li').filter({ has: page.locator('.name', { hasText: name }) })

/// The Power and battery screen of a device reporting `protects` as its control protection, or
/// reporting none where it is `none`, offering every act.
async function openProtectedPower(page, { protects = 'password', facts = [], curve = false } = {}) {
	await openChannel(page, ...(protects === 'none' ? [] : [protection(protects)]), ...facts)
	await answer(page, 'power', message({ type: 'acts', acts: ['restart', 'reboot', 'power-off'] }))
	if (curve) await answer(page, 'curve', message(CURVES))
	await openPower(page)
	await expect(page.getByRole('heading', { name: 'Power', exact: true })).toBeVisible()
}

test.describe('a confirmed act on the Power and battery screen', () => {
	test('asks within the confirmation on a fresh channel, and goes ahead once right with no second confirmation', async ({ page }) => {
		await openProtectedPower(page)
		await page.getByRole('button', { name: 'Power off' }).click()
		const confirming = dialog(page, 'Power off the Iti?')
		await expect(confirming).toBeVisible()
		await expect(field(page)).toHaveAttribute('type', 'password')
		await field(page).fill('right')
		await confirming.getByRole('button', { name: 'Power off' }).click()
		await expect.poll(() => acts(page)).toEqual([{ type: 'act', act: 'power-off' }])
		expect(await unlocks(page)).toEqual([true])
		await expect(confirming).toHaveCount(0)
	})

	test('keeps the confirmation open on a wrong password, with the reason, and a right second attempt goes ahead', async ({ page }) => {
		await openProtectedPower(page)
		await page.getByRole('button', { name: 'Restart' }).click()
		const confirming = dialog(page, 'Restart bliti?')
		await field(page).fill('wrong')
		await confirming.getByRole('button', { name: 'Restart' }).click()
		await expect(confirming.getByText('Wrong password.')).toBeVisible()
		await expect(field(page)).toHaveValue('')
		expect(await acts(page)).toEqual([])
		await field(page).fill('right')
		await field(page).press('Enter')
		await expect.poll(() => acts(page)).toEqual([{ type: 'act', act: 'restart' }])
		expect(await unlocks(page)).toEqual([false, true])
	})

	test('does not carry the act out where the operator cancels while the password is checked', async ({ page }) => {
		await openProtectedPower(page)
		await page.evaluate(() => (window.__blitiUnlockDelay = 300))
		await page.getByRole('button', { name: 'Reboot' }).click()
		await field(page).fill('right')
		await dialog(page, 'Reboot the Iti?').getByRole('button', { name: 'Reboot' }).click()
		await dialog(page, 'Reboot the Iti?').getByRole('button', { name: 'Cancel' }).click()
		await page.waitForTimeout(500)
		expect(await acts(page)).toEqual([])
	})

	test('asks again in the confirmation where the device answered locked', async ({ page }) => {
		await openProtectedPower(page, { protects: 'none' })
		await answer(page, 'act', LOCKED)
		await page.getByRole('button', { name: 'Restart' }).click()
		await expect(field(page)).toHaveCount(0)
		await dialog(page, 'Restart bliti?').getByRole('button', { name: 'Restart' }).click()
		await expect(field(page)).toBeVisible()
		await expect(dialog(page, 'Restart bliti?')).toBeVisible()
		await field(page).fill('right')
		await dialog(page, 'Restart bliti?').getByRole('button', { name: 'Restart' }).click()
		await expect.poll(() => acts(page)).toEqual([
			{ type: 'act', act: 'restart' },
			{ type: 'act', act: 'restart' },
		])
	})

	test('says control is not password-protected where it is open, and never asks', async ({ page }) => {
		await openProtectedPower(page, { protects: 'open' })
		await expect(page.getByText('Control is not password-protected.')).toBeVisible()
		await page.getByRole('button', { name: 'Restart' }).click()
		await expect(field(page)).toHaveCount(0)
		await dialog(page, 'Restart bliti?').getByRole('button', { name: 'Restart' }).click()
		await expect.poll(() => acts(page)).toEqual([{ type: 'act', act: 'restart' }])
		expect(await unlocks(page)).toEqual([])
	})

	test('says nothing of protection where control is protected', async ({ page }) => {
		await openProtectedPower(page)
		await expect(page.getByText('Control is not password-protected.')).toHaveCount(0)
	})
})

test.describe('the battery curve', () => {
	test('asks within the reset confirmation, and resets once unlocked', async ({ page }) => {
		await openProtectedPower(page, { facts: [charge], curve: true })
		await page.getByRole('button', { name: 'Reset', exact: true }).click()
		const confirming = dialog(page, 'Reset the charge curve?')
		await field(page).fill('right')
		await confirming.getByRole('button', { name: 'Reset' }).click()
		await expect.poll(async () => (await curveSent(page)).map((each) => each.type)).toEqual(['curve', 'reset'])
	})

	test('asks again where the device answered a reset locked', async ({ page }) => {
		await openProtectedPower(page, { protects: 'none', facts: [charge], curve: true })
		await answer(page, 'reset', LOCKED)
		await page.getByRole('button', { name: 'Reset', exact: true }).click()
		await dialog(page, 'Reset the charge curve?').getByRole('button', { name: 'Reset' }).click()
		await expect(field(page)).toBeVisible()
		await field(page).fill('right')
		await dialog(page, 'Reset the charge curve?').getByRole('button', { name: 'Reset' }).click()
		await expect.poll(async () => (await curveSent(page)).map((each) => each.type)).toEqual(['curve', 'reset', 'reset'])
		await sayOnCurve(page, message({ type: 'accepted' }))
	})
})

test.describe('once unlocked', () => {
	test('a second act, the curve and Apply are not asked for the password', async ({ page }) => {
		await openProtectedPower(page, { facts: [charge], curve: true })
		await answer(page, 'act', message({ type: 'cannot-act', act: 'restart', at: '$', reason: 'busy' }))
		await page.getByRole('button', { name: 'Restart' }).click()
		await field(page).fill('right')
		await dialog(page, 'Restart bliti?').getByRole('button', { name: 'Restart' }).click()
		await expect(page.getByText('busy')).toBeVisible()

		await page.getByRole('button', { name: 'Reboot' }).click()
		await expect(dialog(page, 'Reboot the Iti?')).toBeVisible()
		await expect(field(page)).toHaveCount(0)
		await page.getByRole('button', { name: 'Cancel' }).click()
		await page.getByRole('button', { name: 'Reset', exact: true }).click()
		await expect(field(page)).toHaveCount(0)
		await page.getByRole('button', { name: 'Cancel' }).click()

		await page.getByRole('button', { name: 'Back' }).click()
		await answer(page, 'configure', [message({ type: 'configuration', document: IN_FORCE, capabilities: PI }), stateOf()])
		await openNetworkScreen(page)
		await page.getByLabel('Country').selectOption('FJ')
		await page.getByRole('button', { name: 'Apply' }).click()
		await expect.poll(async () => (await sent(page)).filter((each) => each.type === 'configuration')).toHaveLength(1)
		await expect(field(page)).toHaveCount(0)
		expect(await unlocks(page)).toEqual([true])
	})

	test('a reconnect, as after a reboot the operator asked for, asks again', async ({ page }) => {
		await openProtectedPower(page)
		await page.getByRole('button', { name: 'Reboot' }).click()
		await field(page).fill('right')
		await dialog(page, 'Reboot the Iti?').getByRole('button', { name: 'Reboot' }).click()
		await expect.poll(() => acts(page)).toEqual([{ type: 'act', act: 'reboot' }])

		await emit(page, message({ type: 'going-away', act: 'reboot', cause: 'manual-control' }))
		await returns(page, 'ok')
		await answer(page, 'power', message({ type: 'acts', acts: ['restart', 'reboot', 'power-off'] }))
		await closeChannel(page)
		await expect(page.getByRole('status')).toHaveCount(0)
		await feed(page, protection('password'))
		await openPower(page)
		await page.getByRole('button', { name: 'Restart' }).click()
		await expect(field(page)).toBeVisible()
	})
})

test.describe('the Status screen rows', () => {
	async function openStatus(page, { tailscale = 'running', tamanu = 'running', acts = {} } = {}) {
		await openChannel(page, protection('password'), fact('tailscale-state', tailscale), fact('tamanu-state', tamanu))
		await standingActs(page, acts)
		if (acts.tailscale) await sayOnTailscale(page, { type: 'tailscale-acts', acts: acts.tailscale })
		if (acts.tamanu) await sayOnTamanu(page, { type: 'tamanu-acts', acts: acts.tamanu })
	}
	const sentActs = async (page, sent) => (await sent(page)).filter((each) => each.type.endsWith('-act'))

	test('ask within the Tamanu restart confirmation', async ({ page }) => {
		await openStatus(page, { acts: { tamanu: ['restart'] } })
		await row(page, 'Tamanu').getByRole('button', { name: 'Restart' }).click()
		const confirming = dialog(page, 'Restart Tamanu?')
		await field(page).fill('right')
		await confirming.getByRole('button', { name: 'Restart' }).click()
		await expect.poll(() => sentActs(page, tamanuSent)).toEqual([{ type: 'tamanu-act', act: 'restart' }])
	})

	test('ask within the confirmation to cancel a sign-in', async ({ page }) => {
		await openStatus(page, { tailscale: 'needs-approval', acts: { tailscale: ['log-out'] } })
		await row(page, 'Tailscale').getByRole('button', { name: 'Cancel' }).click()
		const confirming = dialog(page, 'Cancel the sign-in?')
		await expect(field(page)).toBeVisible()
		await field(page).fill('right')
		await confirming.getByRole('button', { name: 'Cancel sign-in' }).click()
		await expect.poll(() => sentActs(page, tailscaleSent)).toEqual([{ type: 'tailscale-act', act: 'log-out' }])
	})

	test('ask beneath Turn on, which is not confirmed, going ahead in its words or cancelling', async ({ page }) => {
		await openStatus(page, { tailscale: 'stopped', acts: { tailscale: ['turn-on', 'netcheck'] } })
		await row(page, 'Tailscale').getByRole('button', { name: 'Turn on' }).click()
		const asking = row(page, 'Tailscale').getByRole('alertdialog', { name: 'Device password' })
		await expect(asking).toBeVisible()
		await asking.getByRole('button', { name: 'Cancel' }).click()
		await expect(asking).toHaveCount(0)
		expect(await sentActs(page, tailscaleSent)).toEqual([])

		await row(page, 'Tailscale').getByRole('button', { name: 'Turn on' }).click()
		await field(page).fill('right')
		await asking.getByRole('button', { name: 'Turn on' }).click()
		await expect.poll(() => sentActs(page, tailscaleSent)).toEqual([{ type: 'tailscale-act', act: 'turn-on' }])
	})

	test('ask beneath Turn on where the device answered it locked', async ({ page }) => {
		await openChannel(page, fact('tailscale-state', 'stopped'), fact('tamanu-state', 'running'))
		await standingActs(page, { tailscale: ['turn-on'] })
		await sayOnTailscale(page, { type: 'tailscale-acts', acts: ['turn-on'] })
		await answer(page, 'tailscale-act', LOCKED)
		await row(page, 'Tailscale').getByRole('button', { name: 'Turn on' }).click()
		await expect(field(page)).toBeVisible()
		await field(page).fill('right')
		await row(page, 'Tailscale').getByRole('button', { name: 'Turn on' }).click()
		await expect.poll(async () => (await sentActs(page, tailscaleSent)).length).toBe(2)
	})

	test('do not ask for a network check', async ({ page }) => {
		await openStatus(page, { tailscale: 'running', acts: { tailscale: ['netcheck'] } })
		await row(page, 'Tailscale').getByRole('button', { name: 'Network check' }).click()
		await expect(field(page)).toHaveCount(0)
		await expect.poll(() => sentActs(page, tailscaleSent)).toEqual([{ type: 'tailscale-act', act: 'netcheck' }])
	})
})

test.describe('the Tailscale screens', () => {
	async function openTailscale(page, acts) {
		await openChannel(page, protection('password'), fact('hostname', 'clinic-iti-07'), fact('tailscale-state', 'running'))
		await standingActs(page, { tailscale: acts })
		await sayOnTailscale(page, { type: 'tailscale-acts', acts })
		await page.getByRole('button', { name: 'Advanced' }).click()
		await page.getByRole('button', { name: 'Tailscale', exact: true }).click()
	}

	test('ask within the confirmation to turn off', async ({ page }) => {
		await openTailscale(page, ['turn-off', 'log-out', 'netcheck'])
		await page.getByRole('button', { name: 'Turn off' }).click()
		await field(page).fill('right')
		await dialog(page, 'Turn off Tailscale?').getByRole('button', { name: 'Turn off' }).click()
		await expect.poll(async () => (await tailscaleSent(page)).at(-1)).toEqual({ type: 'tailscale-act', act: 'turn-off' })
	})

	test('ask within the confirmation to log out', async ({ page }) => {
		await openTailscale(page, ['turn-off', 'log-out'])
		await page.getByRole('button', { name: 'Log out' }).click()
		await expect(dialog(page, 'Log out?')).toBeVisible()
		await expect(field(page)).toBeVisible()
	})

	test('ask beneath Connect on the sign-in screen, and send the key once unlocked', async ({ page }) => {
		await openChannel(page, protection('password'), fact('hostname', 'clinic-iti-07'), fact('tailscale-state', 'needs-login'))
		await standingActs(page, { tailscale: ['sign-in', 'netcheck'] })
		await sayOnTailscale(page, { type: 'tailscale-acts', acts: ['sign-in', 'netcheck'] })
		await page.getByRole('button', { name: 'Connect', exact: true }).click()
		await expect(page.getByRole('heading', { level: 1 })).toHaveText('Connect to Tailscale')
		await page.getByLabel('Auth key').fill('tskey-auth-kQ9')
		await page.locator('.form .go').getByRole('button').click()
		const asking = dialog(page, 'Device password')
		await expect(asking).toBeVisible()
		await field(page).fill('right')
		await asking.getByRole('button', { name: 'Connect' }).click()
		await expect
			.poll(async () => (await tailscaleSent(page)).filter((each) => each.type === 'tailscale-act'))
			.toEqual([{ type: 'tailscale-act', act: 'sign-in', method: 'auth-key', key: 'tskey-auth-kQ9' }])
	})
})

test.describe('the network settings screen', () => {
	async function openProtectedNetwork(page, document = IN_FORCE) {
		await openChannel(page, protection('password'))
		await answer(page, 'configure', [message({ type: 'configuration', document, capabilities: PI }), stateOf()])
		await openNetworkScreen(page)
		await page.getByRole('heading', { name: 'Connections' }).waitFor()
	}
	const configurations = async (page) => (await sent(page)).filter((each) => each.type === 'configuration')

	test('opens, scans and edits with no password, and asks beside Apply keeping the edits', async ({ page }) => {
		await openProtectedNetwork(page)
		await page.getByLabel('Country').selectOption('FJ')
		await expect(field(page)).toHaveCount(0)
		await page.getByRole('button', { name: 'Apply' }).click()
		await expect(field(page)).toBeVisible()
		await expect(page.getByText('1 change not applied.')).toBeVisible()
		expect(await configurations(page)).toEqual([])
		await field(page).fill('right')
		await page.getByRole('button', { name: 'Apply' }).click()
		await expect.poll(async () => (await configurations(page)).map((each) => each.document['regulatory-domain'])).toEqual(['FJ'])
	})

	test('goes back to editing with the edits where the device answers a proposal locked, and asks beside Apply', async ({ page }) => {
		await openChannel(page)
		await answer(page, 'configure', [message({ type: 'configuration', document: IN_FORCE, capabilities: PI }), stateOf()])
		await openNetworkScreen(page)
		await answer(page, 'configuration', LOCKED)
		await page.getByLabel('Country').selectOption('FJ')
		await page.getByRole('button', { name: 'Apply' }).click()
		await expect(field(page)).toBeVisible()
		await expect(page.locator('.bar-state.sticky')).toHaveAttribute('data-stage', 'editing')
		await expect(page.getByLabel('Country')).toHaveValue('FJ')
		await field(page).fill('right')
		await page.getByRole('button', { name: 'Apply' }).click()
		await expect.poll(async () => (await configurations(page)).length).toBe(2)
	})

	test('shows a withheld passphrase as hidden, and Show asks for the password in place and then shows it', async ({ page }) => {
		await openProtectedNetwork(page, withholding(IN_FORCE))
		await openCandidate(page, 'Clinic-Staff')
		const passphrase = page.locator('.candidate').getByLabel('Passphrase')
		await expect(passphrase).toHaveAttribute('type', 'password')
		await expect(passphrase).toBeDisabled()
		await page.getByRole('button', { name: 'Show' }).click()
		await field(page).fill('right')
		await dialog(page, 'Device password').getByRole('button', { name: 'Show' }).click()
		await say(page, message({ type: 'configuration', document: IN_FORCE }))
		await expect(page.locator('.candidate').getByLabel('Passphrase')).toHaveValue('correct horse battery')
		await expect(field(page)).toHaveCount(0)
	})

	test('keeps each untouched secret as the device holds it when applying after unlocking', async ({ page }) => {
		await openProtectedNetwork(page, withholding(IN_FORCE))
		await openCandidate(page, 'Clinic-Staff')
		await page.getByLabel('Name', { exact: true }).fill('Clinic staff')
		await page.getByRole('button', { name: 'Apply' }).click()
		await field(page).fill('right')
		await page.getByRole('button', { name: 'Apply' }).click()
		await expect.poll(() => unlocks(page)).toEqual([true])
		// Nothing is proposed while a secret is still withheld.
		expect(await configurations(page)).toEqual([])
		await say(page, message({ type: 'configuration', document: IN_FORCE }))
		await expect.poll(async () => (await configurations(page)).length).toBe(1)
		const [{ document }] = await configurations(page)
		expect(document.attachments[3]).toEqual({ ...IN_FORCE.attachments[3], label: 'Clinic staff' })
		expect(document.attachments[4]).toEqual(IN_FORCE.attachments[4])
	})
})

test.describe('the simple network screens', () => {
	test('ask beneath the hotspot switch, showing it as left, and turn it back on cancelling', async ({ page }) => {
		await openSetup(page, { document: SHARING, capabilities: PI, facts: [protection('password'), carrier(), address('eth0')] })
		await openWay(page, 'Iti hotspot')
		await expect(title(page)).toHaveText('Share hotspot')
		const toggle = page.getByRole('switch', { name: 'Let other devices join' })
		await toggle.click()
		await expect(toggle).toHaveAttribute('aria-checked', 'false')
		const asking = dialog(page, 'Device password')
		await expect(asking.getByRole('button', { name: 'Turn off' })).toBeVisible()
		await asking.getByRole('button', { name: 'Cancel' }).click()
		await expect(toggle).toHaveAttribute('aria-checked', 'true')
		expect(await proposals(page)).toEqual([])

		await toggle.click()
		await field(page).fill('right')
		await asking.getByRole('button', { name: 'Turn off' }).click()
		await expect.poll(async () => (await proposals(page)).length).toBe(1)
		expect((await proposals(page))[0].hotspot.enabled).toBe(false)
	})

	test('ask beneath Connect on Join wifi before proposing', async ({ page }) => {
		await openSetup(page, { document: ON_CABLE, capabilities: PI, facts: [protection('password'), carrier(), address('eth0')] })
		await answer(page, 'scan', message({ type: 'networks', 'access-points': [{ ssid: 'Clinic-Guest', signal: -60, security: ['psk'] }] }))
		await openWay(page, 'Wifi')
		await page.locator('.choices button').filter({ hasText: 'Clinic-Guest' }).click()
		await page.getByLabel('Password', { exact: true }).fill('guest-pass-99')
		await page.getByRole('button', { name: 'Connect' }).click()
		const asking = dialog(page, 'Device password')
		await expect(asking).toBeVisible()
		expect(await proposals(page)).toEqual([])
		await field(page).fill('right')
		await asking.getByRole('button', { name: 'Connect' }).click()
		await expect.poll(async () => (await proposals(page)).length).toBe(1)
		await expect(page.locator('.steps li.current .name')).toHaveText('Connect')
	})

	test('show the passphrase Join wifi holds as hidden, and only once unlocked', async ({ page }) => {
		await openSetup(page, { document: withholding(ON_CABLE), capabilities: PI, facts: [protection('password'), carrier(), address('eth0')] })
		await answer(page, 'scan', message({ type: 'networks', 'access-points': [{ ssid: 'Clinic-Staff', signal: -48, security: ['sae'] }] }))
		await openWay(page, 'Wifi')
		await page.locator('.choices button').filter({ hasText: 'Clinic-Staff' }).click()
		const passphrase = page.getByLabel('Password', { exact: true })
		await expect(passphrase).toHaveValue('')
		await expect(passphrase).toHaveAttribute('placeholder', 'Hidden')
		await page.getByRole('button', { name: 'Show' }).click()
		await field(page).fill('right')
		await dialog(page, 'Device password').getByRole('button', { name: 'Show' }).click()
		await say(page, message({ type: 'configuration', document: ON_CABLE }))
		await expect(passphrase).toHaveValue(STAFF.security.passphrase)
		await expect(passphrase).toHaveAttribute('type', 'text')
	})
})

test.describe('the device view and the field', () => {
	test('gives control protection no tile', async ({ page }) => {
		await openChannel(page, protection('password'), fact('kernel', '6.6.31'))
		await openReadings(page)
		await expect(page.getByText('Control protection')).toHaveCount(0)
		await expect(page.getByText('password', { exact: true })).toHaveCount(0)
	})

	test('is labelled as the device password, not saved by the browser, and leaves nothing in storage', async ({ page }) => {
		await openProtectedPower(page)
		await page.getByRole('button', { name: 'Restart' }).click()
		await expect(field(page)).toHaveAttribute('autocomplete', 'off')
		await expect(field(page)).toHaveAttribute('type', 'password')
		await field(page).fill('right')
		await dialog(page, 'Restart bliti?').getByRole('button', { name: 'Restart' }).click()
		await expect.poll(() => acts(page)).toHaveLength(1)
		const stored = await page.evaluate(async () => {
			const kept = [JSON.stringify(localStorage), JSON.stringify(sessionStorage)]
			for (const { name } of (await indexedDB.databases?.()) ?? []) kept.push(name)
			return kept.join(' ')
		})
		expect(stored).not.toContain('right')
	})
})

test.describe('the fake device', () => {
	async function connected(page) {
		await openReal(page, '/')
		await devMode(page)
		await fakeButton(page).click()
		await page.getByRole('button', { name: 'Connect', exact: true }).click()
		await expect(page.getByRole('heading', { level: 1 })).toHaveText('fake-iti')
	}

	test('protects its control, unlocks with any password, and then acts', async ({ page }) => {
		await connected(page)
		await row(page, 'Tamanu').getByRole('button', { name: 'Restart' }).click()
		await expect(field(page)).toBeVisible()
		await field(page).fill('anything')
		await dialog(page, 'Restart Tamanu?').getByRole('button', { name: 'Restart' }).click()
		await expect(dialog(page, 'Restart Tamanu?')).toHaveCount(0)
		await row(page, 'Tamanu').getByRole('button', { name: 'Restart' }).click()
		await expect(dialog(page, 'Restart Tamanu?')).toBeVisible()
		await expect(field(page)).toHaveCount(0)
	})

	test('withholds its network secrets until unlocked', async ({ page }) => {
		await connected(page)
		await openNetworkScreen(page)
		await openCandidate(page, 'Fake-Staff')
		await expect(page.locator('.candidate').getByLabel('Passphrase')).toBeDisabled()
		await page.getByRole('button', { name: 'Show' }).click()
		await field(page).fill('anything')
		await dialog(page, 'Device password').getByRole('button', { name: 'Show' }).click()
		await expect(page.locator('.candidate').getByLabel('Passphrase')).toHaveValue('fake-passphrase')
	})
})
