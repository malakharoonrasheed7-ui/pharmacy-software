export interface DetectedPrinter {
  name: string;
  portOrUri: string | null;
  kind: "THERMAL" | "USB_RAW" | "STANDARD" | string;
  isDefault: boolean;
  status: string;
}

export interface DetectedScanner {
  name: string;
  devicePath: string;
  connectionType: "USB_HID" | "USB_SERIAL" | string;
  isLikelyScanner: boolean;
}

export interface HardwareDetection {
  platform: string;
  printers: DetectedPrinter[];
  scanners: DetectedScanner[];
  hidKeyboardWedgeReady: boolean;
  checkedAt: string;
}

export interface EscPosPrintResult {
  printed: boolean;
  printerUsed: string;
  bytesSent: number;
  message: string;
}

export interface LicenseStatus {
  status: "TRIAL" | "LICENSED" | "EXPIRED" | string;
  licensedTo: string | null;
  pharmacyName: string | null;
  maxBranches: number;
  expiresAt: string | null;
  daysRemaining: number | null;
  keyPreview: string | null;
  isCommercialActive: boolean;
}
