; Integer helpers, hashing, state copies and text. A, X and Y are 16-bit
; and DB is $7e unless a routine says otherwise. These helpers touch only
; MUL_LO, MUL_HI, REM, MX, MX2, MULA, MULB, NUMX, NUMV and PSTR.
MX2 = $1e
MULA = $78
MULB = $7a
NUMX = $7c
NUMV = $7e

; A times X, unsigned. Returns the low word in A, high word in MUL_HI.
.proc mul16
    .a16
    .i16
    phy
    sta MULA
    stx MULB
    stz MUL_LO
    stz MUL_HI
    ldy #16
@loop:
    asl MUL_LO
    rol MUL_HI
    asl MULB
    bcc @skip
    lda MUL_LO
    clc
    adc MULA
    sta MUL_LO
    bcc @skip
    inc MUL_HI
@skip:
    dey
    bne @loop
    ply
    lda MUL_LO
    rts
.endproc

; MUL_HI:MUL_LO divided by X, unsigned. Quotient low word in A, remainder
; in REM. X and Y survive.
.proc div32
    .a16
    .i16
    phy
    stx MULB
    stz REM
    ldy #32
@loop:
    asl MUL_LO
    rol MUL_HI
    rol REM
    bcs @sub
    lda REM
    cmp MULB
    bcc @next
@sub:
    lda REM
    sec
    sbc MULB
    sta REM
    inc MUL_LO
@next:
    dey
    bne @loop
    ply
    lda MUL_LO
    rts
.endproc

; A divided by X, unsigned.
.proc div16
    .a16
    .i16
    sta MUL_LO
    stz MUL_HI
    jmp div32
.endproc

; Signed absolute value of A.
.proc abs16
    .a16
    cmp #$8000
    bcc @done
    eor #$ffff
    inc a
@done:
    rts
.endproc

; xorshift16: x ^= x << 7; x ^= x >> 9; x ^= x << 8.
.proc mix
    .a16
    sta MX
    asl a
    asl a
    asl a
    asl a
    asl a
    asl a
    asl a
    eor MX
    sta MX
    xba
    and #$00ff
    lsr a
    eor MX
    sta MX
    xba
    and #$ff00
    eor MX
    rts
.endproc

; rnd(seed in A, a in X) = mix(seed ^ mix(a)).
.proc rnd
    .a16
    .i16
    sta MX2
    txa
    jsr mix
    eor MX2
    jmp mix
.endproc

; Rotate-left-three xor hash of the state words.
.proc hash_state
    .a16
    .i16
    lda #0
    ldx #0
@loop:
    cmp #$8000
    rol a
    cmp #$8000
    rol a
    cmp #$8000
    rol a
    eor a:STATE,x
    inx
    inx
    cpx #HASH_LEN
    bne @loop
    rts
.endproc

.proc save_a
    .a16
    .i16
    ldx #STATE
    ldy #SAVEA
    bra copy_state
.endproc
.proc restore_a
    .a16
    .i16
    ldx #SAVEA
    ldy #STATE
    bra copy_state
.endproc
.proc save_b
    .a16
    .i16
    ldx #STATE
    ldy #SAVEB
    bra copy_state
.endproc
.proc restore_b
    .a16
    .i16
    ldx #SAVEB
    ldy #STATE
.endproc
.proc copy_state
    .a16
    .i16
    lda #STATE_LEN-1
    mvn #$7e,#$7e
    rts
.endproc

; ---------------------------------------------------------------- text
; Clear the 32 words of the text row that starts at X.
.proc clear_row
    .a16
    .i16
    ldy #32
@loop:
    stz a:0,x
    inx
    inx
    dey
    bne @loop
    rts
.endproc

; Write the zero-terminated text at PSTR to the shadow at X. X advances.
.proc put_str
    .a16
    .i16
    ldy #0
@loop:
    lda [PSTR],y
    and #$00ff
    beq @done
    phx
    tax
    lda f:char_map,x
    and #$00ff
    ora TEXT_ATTR
    plx
    sta a:0,x
    inx
    inx
    iny
    bra @loop
@done:
    rts
.endproc

; Bank 0 text at the address in A.
.proc put_rom
    .a16
    .i16
    sta PSTR
    lda #0
    sta PSTR+2
    jmp put_str
.endproc

; String number A from the .addr table whose bank 0 address is in Y.
.proc put_table
    .a16
    .i16
    asl a
    sty PSTR
    clc
    adc PSTR
    sta PSTR
    lda #0
    sta PSTR+2
    phy
    ldy #0
    lda [PSTR],y
    ply
    jmp put_rom
.endproc

; Decimal A without leading zeros at X. X advances.
.proc put_num
    .a16
    .i16
    stx NUMX
    ldy #0
@split:
    ldx #10
    jsr div16
    pha
    lda REM
    clc
    adc #27
    tax
    pla
    phx
    iny
    cmp #0
    bne @split
    ldx NUMX
@emit:
    pla
    sta a:0,x
    inx
    inx
    dey
    bne @emit
    rts
.endproc

; Concept name for the key in A at X.
.proc put_name
    .a16
    .i16
    and #$00ff
    ldy #name_text
    jmp put_table
.endproc
