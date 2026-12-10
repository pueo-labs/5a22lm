; The packer validates one immutable RKV1 blob in bank 14 before assembly.
; It stores position-major records. Channel 0 advances its source after
; each 68-byte transfer, while WMADD selects the receiving layer and slot.
.proc restore_scene_prefix
    .a16
    .i16
    sep #$20
    .a8
    stz a:$4300
    lda #$80
    sta a:$4301
.ifdef FASTPATH
    lda #$8e
.else
    lda #$0e
.endif
    sta a:$4304
    ldx #$8000+44
    stx a:$4302
    ldy #0
@slot:
    ldx #0
@layer:
    rep #$20
    .a16
    tya
    clc
    adc layer_address,x
    sta a:$2181
    sep #$20
    .a8
    lda layer_bank,x
    sta a:$2183
    lda #68
    sta a:$4305
    stz a:$4306
    lda #1
    sta a:$420b
    inx
    inx
    cpx #10
    bne @layer
    rep #$20
    .a16
    tya
    clc
    adc #68
    tay
    cpy #PREFIX_LENGTH*68
    sep #$20
    .a8
    bne @slot
    rep #$20
    .a16
    lda #PREFIX_LENGTH-1
    sta a:SEQ_POS
    rts
layer_address: .word $4000,$8400,$0000,$4400,$8800
layer_bank: .word 0,0,1,1,1
.endproc
