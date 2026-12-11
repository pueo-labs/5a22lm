; Consumer defines LAST_PAD, MAP and a ready flag at $0010. DMA channel zero
; is reserved for the 32 by 32 BG map. D and DB are zero.
; Return fresh hardware button edges after auto-read.
.proc pad_edge
    sep #$20
    .a8
@visible:
    lda a:$4212
    bmi @visible
@vblank:
    lda a:$4212
    bpl @vblank
@start:
    lda a:$4212
    bpl @visible
    and #1
    beq @start
@finish:
    lda a:$4212
    and #1
    bne @finish
    rep #$20
    .a16
    lda a:LAST_PAD
    eor #$ffff
    and a:$4218
    ldx a:$4218
    stx a:LAST_PAD
    rts
.endproc

.proc upload_map
    .a8
    lda #$80
    sta VMAIN
    ldx #0
    stx VMADD
    lda #1
    sta a:$4300
    lda #$18
    sta a:$4301
    ldx #MAP
    stx a:$4302
    stz a:$4304
    ldx #2048
    stx a:$4305
    ; Editing can finish outside VBlank. Wait for a fresh full interval.
    lda a:$0010
    beq @transfer
@visible:
    lda a:$4212
    bmi @visible
@blank:
    lda a:$4212
    bpl @blank
@transfer:
    lda #1
    sta a:$420b
    lda #$0f
    sta INIDISP
    rts
.endproc
