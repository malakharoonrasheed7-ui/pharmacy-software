export interface PrescriptionItem {
  id: string;
  medicineId: string;
  matchedMedicineName: string;
  medicineNameWritten: string;
  strength: string | null;
  dosageInstructions: string | null;
  frequency: string | null;
  duration: string | null;
  prescribedQty: number;
  dispensedQty: number;
  remainingQty: number;
  itemNotes: string | null;
}

export interface Prescription {
  id: string;
  prescriptionNo: string;
  customerId: string | null;
  customerName: string | null;
  patientName: string;
  patientAge: string | null;
  prescriberName: string;
  prescriberLicense: string | null;
  prescriptionDate: string;
  expiryDate: string | null;
  isExpired: boolean;
  status: "PENDING_REVIEW" | "VERIFIED" | "PARTIAL" | "DISPENSED" | "CANCELLED";
  requiresReview: boolean;
  verifiedByUsername: string | null;
  verifiedAt: string | null;
  notes: string | null;
  createdByUsername: string;
  createdAt: string;
  updatedAt: string | null;
  items: PrescriptionItem[];
}

export interface PrescriptionAmendment {
  id: string;
  amendmentType: string;
  summary: string;
  reason: string;
  amendedByUsername: string;
  amendedAt: string;
}

export interface PrescriptionDispensing {
  id: string;
  prescriptionItemId: string;
  saleId: string;
  invoiceNumber: string;
  medicineName: string;
  batchNumber: string;
  quantity: number;
  dispensedByUsername: string;
  dispensedAt: string;
}

export interface PrescriptionAttachment {
  id: string;
  originalFilename: string;
  mimeType: string;
  sizeBytes: number;
  sha256Checksum: string;
  uploadedByUsername: string;
  uploadedAt: string;
}

export interface PrescriptionDetail {
  prescription: Prescription;
  amendments: PrescriptionAmendment[];
  dispensings: PrescriptionDispensing[];
  attachments: PrescriptionAttachment[];
}

export interface PrescriptionItemInput {
  medicineId: string;
  medicineNameWritten?: string;
  strength?: string;
  dosageInstructions?: string;
  frequency?: string;
  duration?: string;
  prescribedQty: number;
  itemNotes?: string;
}
