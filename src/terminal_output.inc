; Bank 14 owns the diagnostic keyboard font. The model leaves its six-byte
; decision records and generated IDs in WRAM. Render those IDs after decoding
; the cartridge vocabulary. A screen holds 30 cells per row, up to 16 rows.
.proc show_result
    phb
    phd
    phk
    plb
    rep #$30
    .a16
    .i16
    lda #0
    tcd
    lda a:$1f42
    beq @first
    lda f:$7e27f0
    tax
    sta a:$6c
    lda f:$7e27f2
    sta a:$64
    lda a:$1f46
    dec a
    dec a
    asl a
    tay
    lda a:$1f50,y
    sta a:$68
    bra @token
@first:
    lda #0
    ldx #0
@clear:
    sta f:$7e2800,x
    inx
    inx
    cpx #2048
    bne @clear
    ; Prompt tile numbers are contiguous A..Z. Keep the prompt on row 3.
    ldx #0
    ldy #0
@prompt:
    cpy a:$1f70
    beq @answer
    lda a:$1f72,y
    and #255
    sec
    sbc #64
    sta f:$7e28c2,x
    iny
    inx
    inx
    bra @prompt
@answer:
    stz a:$64
    lda a:$1f4e
    dec a
    asl a
    tay
    lda a:$1f76,y
    sta a:$68
    ldx #386
@token:
    cpx #1410
    bcs @upload
    lda a:$1f46
    dec a
    asl a
    tay
    lda a:$1f50,y
    asl a
    tay
    lda display_offsets,y
    tay
    lda display_pieces,y
    and #255
    sta a:$66
    beq @upload
    lda a:$68
    cmp #1
    bne @letter
    lda display_pieces+1,y
    and #255
    bne @letter
    iny
    dec a:$66
@letter:
    lda a:$66
    beq @upload
    iny
    lda display_pieces,y
    and #255
    sta f:$7e2800,x
    inx
    inx
    inc a:$64
    lda a:$64
    cmp #30
    bne @more
    stz a:$64
    .repeat 4
        inx
    .endrepeat
    cpx #1410
    bcs @upload
@more:
    dec a:$66
    bra @letter
@upload:
    txa
    sta f:$7e27f0
    lda a:$64
    sta f:$7e27f2
    lda a:$1f42
    bne @delta
    stz a:$6c
    lda #2048
    bra @size
@delta:
    txa
    sec
    sbc a:$6c
    bne @size
    jmp @presented
@size:
    sta a:$6e
    sep #$20
    .a8
@wait_visible:
    lda a:$4212
    bmi @wait_visible
@wait_blank:
    lda a:$4212
    bpl @wait_blank
    lda #$80
    sta VMAIN
    lda a:$1f42
    bne @map
    ; Tile 27 is a question mark for pieces outside the compact alphabet.
    lda #$d8
    sta VMADD
    lda #$10
    sta VMADD+1
    ldy #0
@glyph:
    lda unknown_glyph,y
    sta VMDATAL
    stz VMDATAL+1
    iny
    cpy #8
    bne @glyph
@map:
    rep #$20
    .a16
    lda a:$6c
    lsr a
    sta VMADD
    sep #$20
    .a8
    lda #1
    sta a:$4300
    lda #$18
    sta a:$4301
    rep #$20
    .a16
    lda a:$6c
    clc
    adc #$2800
    sta a:$4302
    lda a:$6e
    sta a:$4305
    sep #$20
    .a8
    lda #$7e
    sta a:$4304
    lda #1
    sta a:$420b
    ; Let a full visible field present the result before publishing done.
    ldy #1
@visible:
    lda a:$4212
    bmi @visible
@vblank:
    lda a:$4212
    bpl @vblank
    dey
    bne @visible
@presented:
    rep #$20
    .a16
    inc a:$1f42
    pld
    plb
    rtl
.endproc
unknown_glyph: .byte $e0,$20,$40,0,$40,0,0,0
.byte "5A22LM-DISPLAY",0
display_offsets: .res 1024,0
display_pieces: .res 8192,0
