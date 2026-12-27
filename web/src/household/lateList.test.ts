// A list read while something was added to it (household/lateList.ts).
import { describe, expect, it } from 'vitest'
import { withAdded } from './lateList'

const alex = { id: '1', name: 'Alex' }
const sam = { id: '2', name: 'Sam' }

describe('withAdded', () => {
  it('is what was read when nothing was added meanwhile', () => {
    expect(withAdded([alex, sam], null)).toEqual([alex, sam])
  })

  it('keeps what was added after the read, at the end', () => {
    expect(withAdded([alex], [sam])).toEqual([alex, sam])
  })

  it('lists what was read as well as added once, as it is held', () => {
    expect(withAdded([alex, { ...sam, name: 'read' }], [sam])).toEqual([alex, sam])
  })
})
