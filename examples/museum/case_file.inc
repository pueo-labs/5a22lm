; The last solved ferry case. The archive stores only authored note IDs.
; Record bytes: commit, version, generation, evidence, note, then the
; complements of generation, evidence and note. Publish commit last.
CASE_BASE = $700000
CASE_STRIDE = 8
CASE_BYTES = 8
CASE_MAGIC = $ca
CASE_ACTIVE = $50
CASE_VALID = $52
CASE_SEQ = $54
CASE_SEEN = $56
CASE_NOTE = $58
VISIT_NOTE = $5a
FILE_RETURN = $5c
CASE_CUT_COUNT = $5e

.proc valid_case
    .a8
    .i16
    lda f:CASE_BASE,x
    cmp #CASE_MAGIC
    bne @bad
    lda f:CASE_BASE+1,x
    cmp #1
    bne @bad
    lda f:CASE_BASE+2,x
    eor f:CASE_BASE+5,x
    cmp #$ff
    bne @bad
    lda f:CASE_BASE+3,x
    cmp #4
    bcc @bad
    cmp #8
    bcs @bad
    eor f:CASE_BASE+6,x
    cmp #$ff
    bne @bad
    lda f:CASE_BASE+4,x
    cmp #4
    bcs @bad
    eor f:CASE_BASE+7,x
    cmp #$ff
    bne @bad
    ; A saved comparison must be supported by the recorded inspections.
    lda f:CASE_BASE+4,x
    cmp #2
    bcc @ok
    beq @gull
    lda f:CASE_BASE+3,x
    and #6
    cmp #6
    bne @bad
    bra @ok
@gull:
    lda f:CASE_BASE+3,x
    and #5
    cmp #5
    bne @bad
@ok:
    sec
    rts
@bad:
    clc
    rts
.endproc

.proc read_case
    .a16
    .i16
    stz a:CASE_VALID
    stz a:CASE_SEQ
    stz a:CASE_SEEN
    stz a:CASE_NOTE
    ldx #CASE_STRIDE
    stx a:CASE_ACTIVE
    ldx #0
    sep #$20
    .a8
@slot:
    jsr valid_case
    bcc @next
    lda a:CASE_VALID
    beq @take
    lda a:CASE_SEQ
    inc a
    cmp f:CASE_BASE+2,x
    bne @next
@take:
    stx a:CASE_ACTIVE
    lda #1
    sta a:CASE_VALID
    lda f:CASE_BASE+2,x
    sta a:CASE_SEQ
    lda f:CASE_BASE+3,x
    sta a:CASE_SEEN
    lda f:CASE_BASE+4,x
    sta a:CASE_NOTE
@next:
    cpx #CASE_STRIDE
    beq @done
    ldx #CASE_STRIDE
    bra @slot
@done:
    rep #$20
    .a16
    rts
.endproc

; QA adds a halt after each production byte store, leaving the very same
; battery bytes available for a cold boot under the ordinary cartridge.
.macro case_store offset
    sta f:CASE_BASE+offset,x
.ifdef CUT_CASE
    jsr cut_case
.endif
.endmacro
.ifdef CUT_CASE
.proc cut_case
    .a8
    pha
    inc a:CASE_CUT_COUNT
    lda a:CASE_CUT_COUNT
    cmp cut_at
    bne @resume
@halt:
    bra @halt
@resume:
    pla
    rts
.endproc
.byte "MUSEUM-CUT-AFTER",0
cut_at: .byte 0
.endif

.proc file_case
    .a16
    .i16
    lda a:CASE_ACTIVE
    eor #CASE_STRIDE
    tax
    sep #$20
    .a8
.ifdef CUT_CASE
    stz a:CASE_CUT_COUNT
.endif
    lda #0
    case_store 0
    lda #1
    case_store 1
    lda a:CASE_SEQ
    inc a
    case_store 2
    eor #$ff
    case_store 5
    lda a:SEEN
    case_store 3
    eor #$ff
    case_store 6
    lda a:VISIT_NOTE
    case_store 4
    eor #$ff
    case_store 7
    lda #CASE_MAGIC
    case_store 0
    rep #$20
    .a16
    jmp read_case
.endproc

.proc paint_file
    .a16
    .i16
    say 16, case_file_title
    say 18, filed_solution
.ifdef MUSEUM_GAME
    lda a:FILE_PAIR
    beq :+
    lda a:FILE_TAB
    bne :+
    jsr paint_live_file
    bra @objects
:
.endif
    say 20, filed_author
    ldx #no_note
    lda a:CASE_NOTE
    beq @put
    dec a
    asl
    tax
    lda notes,x
    tax
@put:
    ldy #22*64+4
    jsr text
@objects:
    lda a:CASE_SEEN
    and #3
    asl
    tax
    lda inspections,x
    tax
    ldy #24*64+4
    jsr text
.ifdef MUSEUM_GAME
    lda a:FILE_PAIR
    beq :+
    say 26, file_tabs
    rts
:
.endif
    say 26, close_file
    rts
.endproc
case_file_title: .asciiz "FERRY CASE FILE"
filed_solution: .asciiz "FILED  WINCH KEY"
filed_author: .asciiz "AUTHORED CURATOR NOTE"
no_note: .asciiz "NO NOTE REQUESTED"
inspections: .word key_only, lamp_key, bell_key, all_seen
key_only: .asciiz "INSPECTED  KEY"
lamp_key: .asciiz "INSPECTED  LAMP KEY"
bell_key: .asciiz "INSPECTED  BELL KEY"
all_seen: .asciiz "INSPECTED  LAMP BELL KEY"
close_file: .asciiz "B  CLOSE FILE"
open_file: .asciiz "SELECT  CASE FILE"
