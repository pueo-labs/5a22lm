; Upper viewport uses the Mode 7 map at VRAM word zero. Channel one
; switches to the stationary Mode 1 map at $4000 below the exhibit.
; Font and ordinary exhibit patterns live at $5000 in either view.
TURN_ACTIVE = $60
TURN_ANGLE = $62
TURN_SOURCE = $64
TURN_DEST = $66
TURN_CONFLICT = $68
TURN_PRODUCT = $6a
TURN_PROBED = $6c

.macro parameter register, offset
    lda angles+offset,x
    sta a:register
    lda angles+offset+1,x
    sta a:register
.endmacro
.proc turn_matrix
    .a16
    .i16
    lda a:TURN_ANGLE
    asl
    asl
    asl
    tax
    sep #$20
    .a8
    parameter M7A,0
    parameter M7B,2
    parameter M7C,4
    parameter $211e,6
    rep #$20
    .a16
    rts
.endproc
angles:
; Signed 8.8 inverse transforms at five 22.5-degree stops, scale 1.5.
.word 272,272,$fef0,272
.word 355,147,$ff6d,355
.word 384,0,0,384
.word 355,$ff6d,147,355
.word 272,$fef0,272,272

.proc enter_turn
    .a16
    .i16
    lda #6
    sta a:VIEW
    lda #1
    sta a:TURN_ACTIVE
    sep #$20
    .a8
    lda #$8f
    sta INIDISP
    stz HDMAEN
    lda #7
    sta BGMODE
    lda #$40
    sta BG1SC
    stz M7SEL
    stz BG1HOFS
    stz BG1HOFS
    lda #$ff
    sta BG1VOFS
    sta BG1VOFS
    lda #128
    sta M7X
    stz M7X
    lda #64
    sta a:$2120
    stz a:$2120
    ; Clear the complete low-byte map, including all sampled off-plate
    ; texels. Mode 7 occupies $0000..$3fff; Mode 1 assets stay above it.
    stz VMAIN
    ldx #0
    stx VMADD
    lda #8
    sta a:$4300
    lda #$18
    sta a:$4301
    ldx #zero_tile
    stx a:$4302
.ifdef MUSEUM_GAME
    lda #$8f
    sta a:$4304
.else
    stz a:$4304
.endif
    ldx #$4000
    stx a:$4305
    lda #1
    sta a:$420b
    ; Each of the sixteen 8bpp tiles is a solid CGRAM ink.
    lda #$80
    sta VMAIN
    ldx #0
    stx VMADD
@ink:
    txa
    ldy #64
@fill:
    sta a:$2119
    dey
    bne @fill
    inx
    cpx #16
    bne @ink
    stz VMAIN
    rep #$20
    .a16
    lda a:PICK
    xba
    sta a:TURN_SOURCE
    asl
    clc
    adc a:TURN_SOURCE
    tax                         ; 32 by 24 tile IDs for this plate.
    stz a:TURN_DEST
    ldy #24
@row:
    lda a:TURN_DEST
    sta VMADD
    clc
    adc #128
    sta a:TURN_DEST
    sep #$20
    .a8
    phy
    ldy #32
@column:
    lda turn_maps,x
    sta VMDATAL
    inx
    dey
    bne @column
    ply
    rep #$20
    .a16
    dey
    bne @row
    jsr turn_matrix
    ldx #0
@clear:
    stz a:MAP,x
    inx
    inx
    cpx #2048
    bne @clear
    ldy #16*64+4
    jsr name
    say 18, turn_label
    ldx a:PICK
    lda stamps,x
    and #255
    beq @wave
    say 20, gull_label
    bra @cuts
@wave:
    say 20, wave_label
@cuts:
    ldx a:PICK
    lda cuts,x
    and #255
    cmp #1
    bne @two
    say 22, one_label
    bra @keys
@two:
    say 22, two_label
@keys:
    say 24, turn_keys
    say 26, turn_exit
    sep #$20
    .a8
    lda #$80
    sta VMAIN
    ldx #$4000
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
    lda #1
    sta a:$420b
    stz a:$4310
    lda #5
    sta a:$4311
    ldx #split
    stx a:$4312
.ifdef MUSEUM_GAME
    lda #$8f
    sta a:$4314
.else
    stz a:$4314
.endif
    ; HDMA begins on the next frame. Unblank only at a fresh VBlank.
@visible:
    lda a:$4212
    bmi @visible
@blank:
    lda a:$4212
    bpl @blank
    lda #2
    sta HDMAEN
    lda #15
    sta INIDISP
    rep #$20
    .a16
    rts
.endproc

.proc leave_turn
    .a16
    sep #$20
    .a8
    lda #$8f
    sta INIDISP
    stz HDMAEN
    lda #1
    sta BGMODE
    stz BG1SC
    rep #$20
    .a16
    stz a:TURN_ACTIVE
    lda #1
    sta a:VIEW
    rts
.endproc

; HDMA direct mode, one BGMODE write per interval. 127 lines plus one
; preserve Mode 7 for the entire upper 128 lines.
split: .byte 127,7,1,7,1,1,0
zero_tile: .byte 0
turn_label: .asciiz "INSPECTION TURNTABLE"
turn_keys: .asciiz "LEFT RIGHT TURN    A CENTER"
turn_exit:
.ifdef MUSEUM_GAME
    .asciiz "X LIVE CURATOR     B BACK"
.else
    .asciiz "X AUTHORED NOTE    B BACK"
.endif
turn_open: .asciiz "LEFT RIGHT TURN    B HALL"
