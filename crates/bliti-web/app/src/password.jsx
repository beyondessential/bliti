// The device password (WEB, CPW): whether to ask for it, unlocking the channel with it, and the field it
// is asked in. Asked only at the point of use, and never kept past the device's answer.

import { createContext, useCallback, useContext, useEffect, useId, useMemo, useRef, useState } from 'react'

import { CONTROL_PROTECTION, hasValue, isEnded } from './readings.js'

const CLOSED = 'The connection to the device closed.'

/// What every screen asks the gate: `asks` where the device protects control and the channel is not
/// yet unlocked, `open` where it reports control is not protected, `channel` the channel it speaks
/// of, and `unlock(password)`, which resolves to null once the channel is unlocked or to why not.
export const Gate = createContext({ asks: false, open: false, unlocked: false, channel: 0, unlock: async () => null })

export const useGate = () => useContext(Gate)

/// The gate for the channel open now. Unlocked holds for that channel alone, so a reconnect asks again,
/// and an answer arriving after its channel ended unlocks nothing (WEB).
export function useGateState({ client, channel, connected, entries, onActivity }) {
	const [unlockedOn, setUnlockedOn] = useState(null)
	const now = useRef({ channel, connected })
	now.current = { channel, connected }

	const entry = entries.find((each) => each.fact && each.name === CONTROL_PROTECTION && !isEnded(each))
	const protection = entry ? (hasValue(entry) ? entry.value : 'broken') : null
	const unlocked = connected && unlockedOn === channel

	const unlock = useCallback(
		async (password) => {
			const on = now.current.channel
			let answer
			try {
				answer = await client.unlock(password, { onActivity })
			} catch (error) {
				return error.message ?? String(error)
			}
			if (now.current.channel !== on || !now.current.connected) return CLOSED
			const message = answer?.kind === 'message' ? answer.message : null
			if (message?.type === 'unlocked') {
				setUnlockedOn(on)
				return null
			}
			if (message?.type === 'cannot-act') return message.reason ?? 'The device did not take the password.'
			return answer?.detail ?? 'The device did not answer as expected.'
		},
		[client, onActivity],
	)

	return useMemo(
		() => ({ asks: protection === 'password' && !unlocked, open: protection === 'open', unlocked, channel, unlock }),
		[protection, unlocked, channel, unlock],
	)
}

/// The password being typed where something is asked, and unlocking with it. `proceed(needed, go)`
/// goes at once where no password is needed, and otherwise unlocks first, going only where the device
/// unlocked and nothing reset it meanwhile. The password is cleared once the device answers, on reset,
/// and when the channel ends.
export function usePassword() {
	const gate = useGate()
	const [password, setPassword] = useState('')
	const [fault, setFault] = useState(null)
	const [checking, setChecking] = useState(false)
	const turn = useRef(0)

	const reset = useCallback(() => {
		turn.current += 1
		setPassword('')
		setFault(null)
		setChecking(false)
	}, [])

	useEffect(reset, [gate.channel, reset])

	async function proceed(needed, go) {
		if (!needed) return go()
		const mine = ++turn.current
		setChecking(true)
		setFault(null)
		const why = await gate.unlock(password)
		if (mine !== turn.current) return
		setPassword('')
		setChecking(false)
		if (why) setFault(why)
		else go()
	}

	return { password, setPassword, fault, checking, reset, proceed }
}

/// The field the device password is typed in. Marked so the browser does not offer to save it, and
/// never naming the account it belongs to (WEB).
export function PasswordField({ value, onChange, fault, disabled, onEnter }) {
	const id = useId()
	return (
		<div className="password">
			<label htmlFor={id}>Device password</label>
			<input
				id={id}
				type="password"
				className={fault ? 'field-fault' : undefined}
				aria-invalid={fault ? true : undefined}
				value={value}
				onChange={(event) => onChange(event.target.value)}
				onKeyDown={(event) => event.key === 'Enter' && onEnter?.()}
				disabled={disabled}
				autoComplete="off"
				autoCapitalize="off"
				spellCheck="false"
			/>
			{fault && <p className="why">{fault}</p>}
		</div>
	)
}

/// The password asked within a confirmation, where `needed`.
export function ConfirmPassword({ ask, needed, onEnter }) {
	if (!needed) return null
	return <PasswordField value={ask.password} onChange={ask.setPassword} fault={ask.fault} disabled={ask.checking} onEnter={onEnter} />
}

/// A button that goes ahead, with the spinner while the password is checked.
export function GoButton({ ask, onClick, className, children }) {
	return (
		<button className={className} onClick={onClick} disabled={ask.checking}>
			{ask.checking && <span className="spinner" aria-hidden="true" />}
			{children}
		</button>
	)
}

/// The password asked beneath a control that is not confirmed, where a confirmation would show:
/// going ahead in the control's own words, or cancelling (WEB). `inline` within a bar of its own.
export function PasswordAsk({ ask, label, onGo, onCancel, inline }) {
	const go = () => !ask.checking && onGo()
	return (
		<div className={`${inline ? '' : 'bar-state '}asking-password`} role="alertdialog" aria-label="Device password">
			<PasswordField value={ask.password} onChange={ask.setPassword} fault={ask.fault} disabled={ask.checking} onEnter={go} />
			<div className="row">
				<GoButton ask={ask} onClick={go}>
					{label}
				</GoButton>
				<button
					className="secondary"
					onClick={() => {
						ask.reset()
						onCancel()
					}}
				>
					Cancel
				</button>
			</div>
		</div>
	)
}
