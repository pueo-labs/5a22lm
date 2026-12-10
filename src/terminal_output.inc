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
    lda a:$1f4e
    dec a
    asl a
    sta a:$60
    lda a:$1f46
    asl a
    sta a:$62
    stz a:$64
    ; Save the previous input ID for BOS space handling.
    lda a:$1f4e
    dec a
    asl a
    tay
    lda a:$1f76,y
    sta a:$68
    ldx #386
@token:
    ldy a:$60
    cpy a:$62
    beq @upload
    lda a:$1f50,y
    sta a:$6a
    asl a
    tay
    lda display_offsets,y
    tay
    lda display_pieces,y
    and #255
    sta a:$66
    beq @next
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
    beq @next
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
@next:
    lda a:$6a
    sta a:$68
    inc a:$60
    inc a:$60
    bra @token
@upload:
    sep #$20
    .a8
@wait_visible:
    lda a:$4212
    bmi @wait_visible
@wait_blank:
    lda a:$4212
    bpl @wait_blank
    lda #$80
    sta INIDISP
    sta VMAIN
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
    stz VMADD
    stz VMADD+1
    lda #1
    sta a:$4300
    lda #$18
    sta a:$4301
    rep #$20
    .a16
    lda #$2800
    sta a:$4302
    lda #2048
    sta a:$4305
    sep #$20
    .a8
    lda #$7e
    sta a:$4304
    lda #1
    sta a:$420b
    lda #$0f
    sta INIDISP
    ; Let a full visible field present the result before publishing done.
    ldy #2
@visible:
    lda a:$4212
    bmi @visible
@vblank:
    lda a:$4212
    bpl @vblank
    dey
    bne @visible
    pld
    plb
    rtl
.endproc
unknown_glyph: .byte $e0,$20,$40,0,$40,0,0,0
.byte "5A22LM-DISPLAY",0
display_offsets: .res 1024,0
display_pieces: .res 8192,0
