; Two 1 KiB pages in a standard 2 KiB battery. Each contains a commit byte,
; format version, 16-bit generation, count, three fixed 258-byte postcards,
; then CRC16-CCITT over the version through the last card (initial $ffff).
G_BASE = $700000
G_PAGE_BYTES = 1024
G_PAGE = $40
G_ACTIVE = $42
G_INDEX = $44
G_MODE = $46
G_CRC = $48
G_COUNT = $4a
G_OFFSET = $4c
G_KEEP = $4e
G_TAG = $50
G_DATA = $1000
G_WORK = $1400
CARD = 258
G_BYTES = 4+3*CARD
G_MAGIC = $a7

.proc gallery_crc
    .a8
    .i16
    rep #$20
    .a16
    lda #$ffff
    sta a:G_CRC
    ldx #0
@byte:
    lda a:G_WORK,x
    and #255
    xba
    eor a:G_CRC
    ldy #8
@bit:
    asl
    bcc :+
    eor #$1021
:
    dey
    bne @bit
    sta a:G_CRC
    inx
    cpx #G_BYTES
    bne @byte
    sep #$20
    .a8
    rts
.endproc

; Reject incomplete pages and invalid field values before using them as sizes.
.proc gallery_read
    .a8
    .i16
    ldx a:G_PAGE
    lda f:G_BASE,x
    cmp #G_MAGIC
    bne @bad
    ldy #0
@copy:
    lda f:G_BASE+1,x
    sta a:G_WORK,y
    inx
    iny
    cpy #G_BYTES
    bne @copy
    lda a:G_WORK
    cmp #1
    bne @bad
    lda a:G_WORK+3
    beq @bad
    cmp #4
    bcs @bad
    sta a:G_COUNT
    jsr gallery_crc
    ldx a:G_PAGE
    rep #$20
    .a16
    lda f:G_BASE+1+G_BYTES,x
    cmp a:G_CRC
    sep #$20
    .a8
    bne @bad
    ldx #4
@record:
    lda a:G_WORK,x
    beq @bad
    cmp #65
    bcs @bad
    lda a:G_WORK+1,x
    cmp #2
    bcs @bad
    ldy #192
    rep #$20
    .a16
    txa
    clc
    adc #66
    tax
    sep #$20
    .a8
@inks:
    lda a:G_WORK,x
    cmp #4
    bcs @bad
    inx
    dey
    bne @inks
    dec a:G_COUNT
    bne @record
    sec
    rts
@bad:
    clc
    rts
.endproc

.proc gallery_init
    .a8
    .i16
    ldx #0
    stx a:G_PAGE
    stx a:G_MODE
    stx a:G_INDEX
    stx a:G_TAG
@clear:
    stz a:G_DATA,x
    inx
    cpx #G_BYTES
    bne @clear
    ldx #G_PAGE_BYTES
    stx a:G_ACTIVE
    jsr gallery_read
    bcc @second
    jsr gallery_accept
@second:
    ldx #G_PAGE_BYTES
    stx a:G_PAGE
    jsr gallery_read
    bcc @done
    lda a:G_DATA+3
    beq @take
    rep #$20
    .a16
    lda a:G_DATA+1
    inc a
    cmp a:G_WORK+1
    sep #$20
    .a8
    bne @done
@take:
    jsr gallery_accept
@done:
    rts
.endproc

.proc gallery_accept
    .a8
    .i16
    ldx a:G_PAGE
    stx a:G_ACTIVE
    ldx #0
@copy:
    lda a:G_WORK,x
    sta a:G_DATA,x
    inx
    cpx #G_BYTES
    bne @copy
    rts
.endproc

.proc gallery_save
    .a16
    .i16
    lda a:G_ACTIVE
    eor #G_PAGE_BYTES
    sta a:G_PAGE
    ; Start the inactive page by making its commit marker invalid.
    ldx a:G_PAGE
    sep #$20
    .a8
    lda #0
    sta f:G_BASE,x
    lda #1
    sta a:G_WORK
    rep #$20
    .a16
    lda a:G_DATA+1
    inc a
    sta a:G_WORK+1
    sep #$20
    .a8
    lda a:G_DATA+3
    cmp #3
    bcs :+
    inc a
:
    sta a:G_WORK+3
    ldx #0
@shift:
    lda a:G_DATA+4,x
    sta a:G_WORK+4+CARD,x
    inx
    cpx #2*CARD
    bne @shift
    lda a:LENGTH
    sta a:G_WORK+4
    lda a:COOL
    sta a:G_WORK+5
    ldx #0
@prompt:
    lda #0
    cpx a:LENGTH
    bcs :+
    lda a:DRAFT,x
:
    sta a:G_WORK+6,x
    inx
    cpx #64
    bne @prompt
    ldx #0
@pixels:
    lda a:CELLS,x
    sta a:G_WORK+70,x
    inx
    cpx #192
    bne @pixels
    jsr gallery_crc
    ldx a:G_PAGE
    ldy #0
@write:
    lda a:G_WORK,y
    sta f:G_BASE+1,x
    inx
    iny
    cpy #G_BYTES
    bne @write
    rep #$20
    .a16
    lda a:G_CRC
    sta f:G_BASE+1,x
    sep #$20
    .a8
    ldx a:G_PAGE
    lda #G_MAGIC
    sta f:G_BASE,x
    jsr gallery_accept
    lda #1
    sta a:G_TAG
    rep #$20
    .a16
    rts
.endproc

.proc gallery_show
    .a16
    .i16
    ; Current working prompt stays in DRAFT. Browsing only changes the
    ; rendered cells and palette; returning re-renders the working prompt.
    lda a:G_INDEX
    xba
    clc
    adc a:G_INDEX
    adc a:G_INDEX
    tax                         ; index * 258
    stx a:G_OFFSET
    sep #$20
    .a8
    lda a:G_DATA+5,x
    sta a:COOL
    ldy #0
@pixels:
    lda a:G_DATA+70,x
    sta a:CELLS,y
    inx
    iny
    cpy #192
    bne @pixels
    rep #$20
    .a16
    rts
.endproc

.proc picture_controls
    .a16
    .i16
    ldy #26*64+2
    lda a:G_MODE
    bne @album
    ldx #picture_hint
    jsr gallery_text
    ldy #27*64+2
    lda a:G_TAG
    cmp #1
    beq @saved
    cmp #2
    beq @empty
.ifdef POSTCARD_TURN
    ldx #turn_hint
    jmp gallery_text
.else
    rts
.endif
@saved:
    ldx #saved_hint
    bra @label
@empty:
    ldx #empty_hint
@label:
    jmp gallery_text
@album:
    ldx #browse_hint
    jsr gallery_text
    ldy #0
    ldx a:G_OFFSET
    lda a:G_DATA+4,x
    and #255
    sta a:G_KEEP
@prompt:
    lda a:G_DATA+6,x
    and #255
    jsr put_letter
    inx
    dec a:G_KEEP
    bne @prompt
    ldy #27*64+2
    ldx #card_hint
    jsr gallery_text
    lda a:G_INDEX
    jsr gallery_number
    ldx #of_hint
    jsr gallery_text
    lda a:G_DATA+3
    and #255
    dec a
    jmp gallery_number
.endproc

.proc gallery_number
    .a16
    asl
    tax
    lda number_names,x
    tax
    jmp gallery_text
.endproc

.proc gallery_text
    .a16
    .i16
@next:
    lda a:0,x
    and #255
    beq @done
    jsr put_letter
    inx
    bra @next
@done:
    rts
.endproc

picture_hint: .asciiz "START EDIT  X SAVE  Y GALLERY"
.ifdef POSTCARD_TURN
turn_hint: .asciiz "A POSTCARD TURNTABLE"
.endif
saved_hint: .asciiz "POSTCARD SAVED"
empty_hint: .asciiz "GALLERY EMPTY"
browse_hint: .asciiz "L NEWER  R OLDER  B RETURN"
card_hint: .asciiz "CARD "
of_hint: .asciiz " OF "

number_names: .word first_number,second_number,third_number
first_number: .asciiz "ONE"
second_number: .asciiz "TWO"
third_number: .asciiz "THREE"
