-- Satu tagihan hanya boleh punya satu pembayaran aktif.
create unique index if not exists bill_payments_bill_uniq on bill_payments(bill_id);
