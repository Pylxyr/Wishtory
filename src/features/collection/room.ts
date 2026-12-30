/** How the wall and the stage share the page: side by side, the stage above the wall, or over it when a face is opened. */
export type Arrangement = 'beside' | 'above' | 'over';

/** By the room of the page, in rem. */
export const arrange = (width: number, height: number): Arrangement => (width < 44 ? 'over' : height > 1.3 * width ? 'above' : 'beside');

/**
 * Whether a stage, by its room in rem, has little height for words that stand under its picture: they are then set closer and
 * the lines of the list are lower, so that three of them fit. Beside the picture, which they do where the stage is wider than
 * 1.3 times its height (its styles ask the same), they have the whole height.
 */
export const isLow = (width: number, height: number): boolean => height < 30 && width <= 1.3 * height;
