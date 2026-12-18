export type Point = Readonly<{ x: number; y: number }>
export type Size = Readonly<{ width: number; height: number }>

type Loading = { kind: 'loading'; viewport: Size }
export type Viewing = {
  kind: 'viewing'
  natural: Size
  viewport: Size
  zoom: number | 'fit'
  offset: Point
}

type Pressed = { kind: 'pressed'; pointerId: number; button: 0 | 1 | 2; start: Point }
type Panning = { kind: 'panning'; pointerId: number; previous: Point }

// The base holds the current view. Dropping the transient frame never undoes a pan.
export type ViewerStack = readonly [] | readonly [Loading] | readonly [Viewing]
  | readonly [Viewing, Pressed | Panning]

// Positions and anchors are CSS pixels relative to the centre of the image stage.
type PointerSample = { pointerId: number; point: Point; buttons: number }
export type ViewerAction =
  | { type: 'open' | 'close' | 'error' }
  | { type: 'loaded'; natural: Size }
  | { type: 'resize'; viewport: Size }
  | ({ type: 'down' | 'up'; button: number } & PointerSample)
  | ({ type: 'move' } & PointerSample)
  | { type: 'interrupt'; pointerId?: number }
  | { type: 'reset'; zoom: 1 | 'fit' }
  | { type: 'zoom'; steps: number; anchor?: Point }
  | { type: 'pan'; delta: Point }
