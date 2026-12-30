import { createContext, use } from 'react';

import { cameraReader } from './reader';

/** The reader screens scan with: the device's camera. Tests put their own in its place. */
export const BarcodeReaderContext = createContext(cameraReader);

export const useBarcodeReader = () => use(BarcodeReaderContext);
