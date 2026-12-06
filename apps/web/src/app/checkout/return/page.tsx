import { Suspense } from "react";
import PaymentReturn from "./PaymentReturn";

export const metadata = { title: "نتیجه پرداخت | Moji Commerce OS", robots: { index: false } };

export default function PaymentReturnPage() {
  return (
    <div className="min-h-[70vh] flex items-center justify-center px-4 py-16">
      <Suspense fallback={null}>
        <PaymentReturn />
      </Suspense>
    </div>
  );
}
