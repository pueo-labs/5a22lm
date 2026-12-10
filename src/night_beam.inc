; Four complete BG2 maps are resident in VRAM. Select one without DMA or
; touching a PPU multiply latch. Called in A8 with the accumulator disposable.
.macro sweep_beam
    lda f:$7e3310
    inc a
    and #$7f
    sta f:$7e3310
    and #$70
    cmp #$40
    bcc :+
    eor #$70
:
    lsr a
    lsr a
    ora #$50
    sta f:$002108
.endmacro
