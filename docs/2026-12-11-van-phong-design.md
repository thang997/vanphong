# Văn Phòng — thiết kế bản đầu (2026-12-11)

## Mục đích
App cho nhân viên văn phòng: (1) xem PDF + kiểm chữ ký số, (2) soát hợp đồng Word — chuẩn hoá định dạng chung và tìm
lỗi chính tả, **không sửa nội dung**. Dễ dùng, trực quan, đẹp; không phải công cụ cho dev.

## Phạm vi bản đầu
- **PDF**: giữ nguyên chức năng của app PDF trong DevStation (xem, tìm, in, thumbnail/mục lục, kiểm chữ ký số đầy đủ,
  danh sách tin cậy, xem bản lúc ký, che thông tin vĩnh viễn bằng MuPDF tải lần đầu, đặt làm app PDF mặc định, mở từ Explorer).
  Chỉ làm lại giao diện.
- **Soát văn bản (.docx)**:
  - Định dạng theo mẫu "Hợp đồng chung" (sửa được): A4, Times New Roman 13, lề trên/dưới 20 mm, trái 30, phải 15,
    căn đều, giãn dòng 1,15, bỏ màu chữ/tô nền, gộp font. Tự áp dụng (không đổi chữ nào).
  - Chính tả: luật cố định (lỗi gõ, lặp từ, khoảng trắng/dấu câu, cặp từ hay sai: sử lý→xử lý…). Người dùng duyệt từng lỗi
    (Sửa / Bỏ qua). Lỗi chấp nhận ghi vào file dưới dạng **Track Changes** của Word.
  - Lưu ra bản sao `<tên>-da-soat.docx`, không ghi đè file gốc.
- Chưa có ở bản đầu: soát chính tả bằng AI, tự cập nhật, icon riêng, đa nền tảng.

## Cách làm đã chọn
- Hướng giao diện A "Bàn làm việc" (người dùng chọn qua mockup): menu trái, trang chủ có 2 thẻ việc chính + file gần đây.
- Soát văn bản làm trong app (Rust tự đọc/sửa XML trong .docx) thay vì dùng nd30fmt (Python, tự sửa thẳng không Track Changes).
  Bộ quy tắc tham khảo nd30fmt (MIT).
- Một cửa sổ, chỉ tiếng Việt.

## Quyết định của người làm (có thể đổi)
- Tên tạm "Văn Phòng", thư mục `D:\vanphong`, identifier `vn.pontea.vanphong`, icon tạm lấy của DevStation.
