/** How the wall and the stage share the page: side by side, the stage above the wall, or over it when a face is opened. */
export type Arrangement = 'beside' | 'above' | 'over';

/** By the room of the page, in rem. */
export const arrange = (width: number, height: number): Arrangement => (width < 44 ? 'over' : height > 1.3 * width ? 'above' : 'beside');
