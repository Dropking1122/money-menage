-- Tagihan berulang: 'once' (sekali bayar) atau 'monthly' (dibuatkan otomatis bulan berikutnya setelah dibayar).
alter table bills add column repeat_kind text not null default 'once'
    check (repeat_kind in ('once', 'monthly'));
