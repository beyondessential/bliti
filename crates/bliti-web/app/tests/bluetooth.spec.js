// Turning a device's Bluetooth off and on (BTC) as the application offers it: the Bluetooth section
// of the Power and battery screen (CSCR), the notice the Status screen shows while it is off (STAT),
// its tile in the device view (VIEW), and what the application does once the device goes off the air
// (WEB). Driven through a fake device at the message layer.

import { expect, test } from '@playwright/test'

import {
	answer,
	bluetoothSent,
	closeChannel,
	emit,
	feed,
	message,
	openChannel,
	openChecking,
	openPower,
	openReadings,
	powerSent,
	sayOnBluetooth,
	standingActs,
} from './fake-client.js'

const bluetooth = (value, at = 1) =>
	message({
		type: 'fact',
		at,
		fact: 'bluetooth',
		traits: {
			status:
				value === 'off'
					? { is: 'warning', reason: 'the device goes off the air when the window ends' }
					: { is: 'passed' },
		},
		kind: 'text',
		value,
	})
// The window opened at `at`, ten minutes long, as the device stamps it (NFO).
const windowLeft = (at) =>
	message({ type: 'fact', at, fact: 'bluetooth-window-left', traits: { status: { is: 'passed' } }, kind: 'duration', value: 600 })
// A reading stamped `at`, which is what the application reads the device's clock from.
const stamp = (at) =>
	message({ type: 'reading', at, measurement: 'cpu-usage', traits: { status: { is: 'passed' } }, kind: 'fraction', value: 0.1 })

/// The acts the page has asked for on Bluetooth streams, in order.
const actsSent = async (page) => (await bluetoothSent(page)).filter((each) => each.type === 'bluetooth-act')

const section = (page) => page.locator('section').filter({ has: page.getByRole('heading', { name: 'Bluetooth' }) })
const notice = (page) => page.locator('section.bluetooth-off')

/// Open the Power and battery screen of a device whose Bluetooth streams list `acts`. Every stream is
/// answered alike, since the Status screen's notice opens one of its own while Bluetooth is off, at a
/// moment of its own.
async function openBluetooth(page, acts, ...facts) {
	await openChannel(page, ...facts)
	await answer(page, 'power', message({ type: 'acts', acts: ['reboot'] }))
	await standingActs(page, { bluetooth: acts })
	await openPower(page)
}

test.describe('the Bluetooth section', () => {
	test('sits between power and battery, opening a Bluetooth stream and closing it on leaving', async ({ page }) => {
		await openBluetooth(page, ['turn-off'])
		await expect(page.locator('section h2')).toHaveText(['Power', 'Bluetooth'])
		// This screen's alone: the Status screen opens none while Bluetooth is on.
		expect(await bluetoothSent(page)).toEqual([{ type: 'bluetooth' }])
		await page.getByRole('button', { name: 'Back', exact: true }).click()
		expect(await page.evaluate(() => window.__blitiBluetoothStreams[0].closedByPage)).toBe(true)
	})

	test('is left out until the device lists its acts, and where it lists none', async ({ page }) => {
		await openBluetooth(page, [])
		await expect(section(page)).toHaveCount(0)
	})

	test('asks for nothing until turning off is confirmed, and says what it means', async ({ page }) => {
		await openBluetooth(page, ['turn-off'])
		await section(page).getByRole('button', { name: 'Turn off' }).click()
		const confirming = page.getByRole('alertdialog', { name: 'Turn Bluetooth off?' })
		await expect(confirming).toContainText('Every connection to the Iti ends.')
		await expect(confirming).toContainText('USER button')
		await expect(confirming).toContainText('ten minutes')
		expect(await actsSent(page)).toEqual([])

		await confirming.getByRole('button', { name: 'Cancel' }).click()
		expect(await actsSent(page)).toEqual([])
	})

	test('once turning off is accepted, says so in place of the Status screen and does not reconnect', async ({
		page,
	}) => {
		await openBluetooth(page, ['turn-off'])
		await answer(page, 'bluetooth-act', message({ type: 'bluetooth-accepted' }))
		await section(page).getByRole('button', { name: 'Turn off' }).click()
		await page.getByRole('alertdialog').getByRole('button', { name: 'Turn off' }).click()
		expect(await actsSent(page)).toEqual([{ type: 'bluetooth-act', act: 'turn-off' }])

		await expect(page.getByRole('status')).toHaveText('Turning Bluetooth off…')
		await closeChannel(page)
		await expect(page.getByRole('button', { name: 'Find my Iti' })).toBeVisible()
		await expect(page.getByText('Press the USER button inside the Iti first.')).toBeVisible()
		expect(await page.evaluate(() => window.__blitiReconnects)).toBe(0)
	})

	test('turns Bluetooth on without a confirmation', async ({ page }) => {
		await openBluetooth(page, ['turn-off', 'turn-on'], bluetooth('off'))
		await section(page).getByRole('button', { name: 'Turn on' }).click()
		await expect(page.getByRole('alertdialog')).toHaveCount(0)
		expect(await actsSent(page)).toEqual([{ type: 'bluetooth-act', act: 'turn-on' }])
	})

	test('offers the acts again once a turn-on is accepted, which nothing follows', async ({ page }) => {
		await openBluetooth(page, ['turn-off', 'turn-on'], bluetooth('off'))
		await section(page).getByRole('button', { name: 'Turn on' }).click()
		await expect(section(page).getByRole('button', { name: 'Turn on' })).toBeDisabled()
		// The whole of the device's answer to a Bluetooth act, with no result to follow it.
		await sayOnBluetooth(page, { type: 'bluetooth-accepted' })
		await expect(section(page).getByRole('button', { name: 'Turn on' })).toBeEnabled()
		await expect(section(page).getByRole('button', { name: 'Turn off' })).toBeEnabled()
	})

	test('renders the reason of a cannot-act as the device wrote it', async ({ page }) => {
		await openBluetooth(page, ['turn-off', 'turn-on'], bluetooth('off'))
		await section(page).getByRole('button', { name: 'Turn on' }).click()
		await sayOnBluetooth(page, { type: 'cannot-act', act: 'turn-on', at: '$', reason: 'the device is already rebooting' })
		await expect(section(page)).toContainText('the device is already rebooting')
	})

	test('warns that a reboot takes the device off the air while its Bluetooth is off', async ({ page }) => {
		await openBluetooth(page, ['turn-off', 'turn-on'], bluetooth('off'))
		await page.getByRole('button', { name: 'Reboot' }).click()
		await expect(page.getByRole('alertdialog', { name: 'Reboot the Iti?' })).toContainText(
			'off the air until someone presses the USER button',
		)
		expect(await powerSent(page)).toEqual([{ type: 'power' }])
	})
})

test.describe('the Status screen while Bluetooth is off', () => {
	test('says so above the rows, counting down the window, and offers turning Bluetooth on', async ({ page }) => {
		// The window opened two minutes before the newest stamp, so eight minutes are left.
		await openChannel(page, bluetooth('off', 200_000), windowLeft(80_000), stamp(200_000))
		await sayOnBluetooth(page, { type: 'bluetooth-acts', acts: ['turn-off', 'turn-on'] })
		await expect(notice(page)).toContainText('Bluetooth is off.')
		await expect(notice(page)).toContainText(/Time left: (8:00|7:5\d)/)
		const order = await page.locator('.bluetooth-off, .health').evaluateAll((nodes) => nodes.map((node) => node.className))
		expect(order[0]).toContain('bluetooth-off')

		await notice(page).getByRole('button', { name: 'Turn Bluetooth on' }).click()
		await expect(page.getByRole('alertdialog')).toHaveCount(0)
		expect(await actsSent(page)).toEqual([{ type: 'bluetooth-act', act: 'turn-on' }])
	})

	test('announces the state once, keeping the ticking countdown out of the live region', async ({ page }) => {
		await openChannel(page, bluetooth('off', 200_000), windowLeft(80_000), stamp(200_000))
		await expect(notice(page).getByRole('status')).toHaveText('Bluetooth is off. The Iti goes off the air when the window ends.')
		await expect(notice(page)).toContainText(/Time left: (8:00|7:5\d)/)
	})

	test('offers turning Bluetooth on again once an accepted turn-on is not followed', async ({ page }) => {
		await openChannel(page, bluetooth('off'), windowLeft(1))
		await sayOnBluetooth(page, { type: 'bluetooth-acts', acts: ['turn-off', 'turn-on'] })
		await notice(page).getByRole('button', { name: 'Turn Bluetooth on' }).click()
		await expect(notice(page).getByRole('button', { name: 'Turn Bluetooth on' })).toBeDisabled()
		await sayOnBluetooth(page, { type: 'bluetooth-accepted' })
		await expect(notice(page).getByRole('button', { name: 'Turn Bluetooth on' })).toBeEnabled()
	})

	test('renders the reason of a refused turn-on as the device wrote it', async ({ page }) => {
		await openChannel(page, bluetooth('off'), windowLeft(1))
		await sayOnBluetooth(page, { type: 'bluetooth-acts', acts: ['turn-off', 'turn-on'] })
		await notice(page).getByRole('button', { name: 'Turn Bluetooth on' }).click()
		await sayOnBluetooth(page, { type: 'cannot-act', act: 'turn-on', at: '$', reason: 'the device could not keep the change' })
		await expect(notice(page)).toContainText('the device could not keep the change')
	})

	test('stops saying so once the device reports Bluetooth on, closing its Bluetooth stream', async ({ page }) => {
		await openChannel(page, bluetooth('off'), windowLeft(1))
		await expect(notice(page)).toBeVisible()
		expect(await bluetoothSent(page)).toEqual([{ type: 'bluetooth' }])
		await feed(page, bluetooth('on', 2))
		await expect(notice(page)).toHaveCount(0)
		await expect.poll(() => page.evaluate(() => window.__blitiBluetoothStreams[0].closedByPage)).toBe(true)
	})

	test('says nothing while Bluetooth is on, and opens no Bluetooth stream', async ({ page }) => {
		await openChannel(page, bluetooth('on'))
		await expect(page.getByRole('button', { name: 'Advanced' })).toBeVisible()
		await expect(notice(page)).toHaveCount(0)
		expect(await bluetoothSent(page)).toEqual([])
	})
})

test.describe('when the device goes off the air', () => {
	test('a window that ends says so, and the device is offered to be found again once its button is pressed', async ({
		page,
	}) => {
		await openChannel(page, bluetooth('off'), windowLeft(1))
		await emit(page, message({ type: 'going-away', act: 'bluetooth-off', cause: 'window-ended' }))
		await expect(page.getByRole('status')).toHaveText('The Bluetooth window has ended.')
		await closeChannel(page)
		await expect(page.getByText('Press the USER button inside the Iti first.')).toBeVisible()
		expect(await page.evaluate(() => window.__blitiReconnects)).toBe(0)
	})

	test('a reboot announced in the same turn as the batch reporting Bluetooth off still stays off', async ({ page }) => {
		await openChecking(page)
		await page.evaluate(
			([off, going]) => {
				window.__blitiEmit(off)
				window.__blitiEmit({ kind: 'message', message: { type: 'end-of-batch' } })
				window.__blitiEmit(going)
			},
			[bluetooth('off'), message({ type: 'going-away', act: 'reboot', cause: 'manual-control' })],
		)
		await expect(page.getByRole('status')).toHaveText('Rebooting…')
		await closeChannel(page)
		await expect(page.getByText('Press the USER button inside the Iti first.')).toBeVisible()
		expect(await page.evaluate(() => window.__blitiReconnects)).toBe(0)
	})

	test('a reboot while Bluetooth is off does not reconnect, and says the button is needed', async ({ page }) => {
		await openChannel(page, bluetooth('off'), windowLeft(1))
		// Wait for the application to have taken the feed in: whether a reboot leaves the device off
		// the air is read from the device's reported Bluetooth, which only a rendered batch has set.
		await expect(notice(page)).toBeVisible()
		await emit(page, message({ type: 'going-away', act: 'reboot', cause: 'manual-control' }))
		await expect(page.getByRole('status')).toHaveText('Rebooting…')
		await closeChannel(page)
		await expect(page.getByText('Press the USER button inside the Iti first.')).toBeVisible()
		expect(await page.evaluate(() => window.__blitiReconnects)).toBe(0)
	})
})

test.describe('after a device went off the air', () => {
	test('an ordinary link loss on the next device is not said to be Bluetooth off', async ({ page }) => {
		await openChannel(page, bluetooth('off'), windowLeft(1))
		await emit(page, message({ type: 'going-away', act: 'bluetooth-off', cause: 'window-ended' }))
		await closeChannel(page)
		await expect(page.getByText('Press the USER button inside the Iti first.')).toBeVisible()
		await expect(page.getByRole('button', { name: 'Find my Iti' })).toBeVisible()

		await page.getByRole('button', { name: 'Find my Iti' }).click()
		await page.getByRole('button', { name: 'Disconnect' }).waitFor()
		await feed(page, bluetooth('on'))
		await page.waitForTimeout(5_500)
		await closeChannel(page)
		await expect(page.getByText('Lost connection to your Iti')).toBeVisible()
		await expect(page.getByText('Press the USER button inside the Iti first.')).toHaveCount(0)
	})
})

test.describe('the device view', () => {
	test('shows Bluetooth as a tile, with the window left in its reveal', async ({ page }) => {
		await openChannel(page, bluetooth('off', 200_000), windowLeft(80_000), stamp(200_000))
		await openReadings(page)
		const tile = page.locator('.tile').filter({ hasText: 'Bluetooth' })
		await expect(tile).toContainText('Off')
		await tile.click()
		await expect(tile).toContainText('Off the air in')
		await expect(tile).toContainText(/8:00|7:5\d/)
	})
})
